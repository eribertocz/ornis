//! What makes the backups and tests them, in a thread of its own because it takes long.

use super::choosing::{Chosen, Followed, WantedFolder};
use super::kept::{Backups as Known, Ended, KeptBackup};
use super::making::{Backups, NotMade};
use super::running::Doing;
use super::testing::NotTested;
use super::told::{told_of, told_of_test};
use crate::console::engine_of;
use crate::network::Change;
use ornis_backup::BackupInstant;
use ornis_notices::Cause;
use ornis_random::TaskIdentifier;
use ornis_record::Actor;
use ornis_schedule::ASK_AGAIN;
use ornis_task::{Engine, Failure};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, SystemTime};

/// How often a person is asked to try the recovery key (BKP-3.2).
const MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How many times a backup waits a minute for another task before it is told as failed.
const WAITS: usize = 15;
/// How long it waits for what holds the lock without a journal, each time, until the lock is free.
const HELD: Duration = Duration::from_secs(5);
/// How soon a wait hears that `ornis` ends.
const HEARD: Duration = Duration::from_millis(200);

/// Until when a backup that pauses may begin: never by day (PRC-4.1).
#[derive(Clone, Copy, Debug)]
pub(super) struct Limit {
    /// The last instant.
    pub until: SystemTime,
    /// The quiet hour after it.
    pub next: SystemTime,
}

/// Tells how a backup ended.
pub type Tell = Box<dyn FnOnce(&Result<KeptBackup, NotMade>) + Send>;

/// What the thread is asked for.
pub(super) enum Order {
    /// A backup for this actor; with a limit when the schedule asks, and not a person.
    Backup(Actor, Option<Limit>),
    /// A backup that the console began: its task has this identifier, and its end is told there.
    Told(Actor, TaskIdentifier, Tell),
    /// The test of the week.
    Test,
}

/// Whether a person should try the recovery key: a month after the last time, once a test ended well.
fn is_offer_due(known: &Known, now: SystemTime) -> bool {
    let is_tested = known
        .tested
        .as_ref()
        .is_some_and(|tested| tested.outcome == Ended::Good);
    let is_old = |offered: BackupInstant| now.duration_since(offered.time()).is_ok_and(|since| since >= MONTH);
    is_tested && known.offered.is_none_or(is_old)
}

/// What a piece of work changes in the notices, and why it failed.
type Done = (Vec<Change>, Option<Failure>);

/// Another task held the lock all the time.
const fn busy() -> Failure {
    Failure::Disk(ornis_durable::DiskError::Refused)
}

/// What the thread has.
pub(super) struct Worker {
    pub backups: Backups,
    pub engine: Engine,
    pub is_busy: Arc<AtomicBool>,
    /// What the schedule asked for.
    pub doing: Doing,
    /// The folder that the configuration says, and the one that it said at the last look.
    pub wanted: WantedFolder,
    pub seen: Option<PathBuf>,
    /// The folder of the configuration, until it is in use.
    pub chosen: Option<Chosen>,
    /// Whether `ornis` has to start again to see it.
    pub waits_for_a_start: Arc<AtomicBool>,
    /// Whether `ornis` ends: what waits for another task is not begun any more.
    pub is_ending: Arc<AtomicBool>,
}

impl Worker {
    /// Look at what is due whatever is asked, and do each of `ordered`, until nobody listens to the `changes`.
    pub fn go_on(mut self, ordered: &Receiver<Order>, changes: &Sender<Vec<Change>>) {
        self.backups.end_the_last();
        while changes.send(self.look()).is_ok() {
            match ordered.recv_timeout(ASK_AGAIN) {
                Ok(order) => {
                    if changes.send(self.follow(order)).is_err() {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// The services of a pause that ended, the copies that stayed, the folder of the configuration, and the notices of the
    /// folder and of the key.
    fn look(&mut self) -> Vec<Change> {
        self.backups.doors.start_paused();
        self.backups.doors.clear_what_stayed();
        let mut changes = self.look_at_chosen();
        let doors = &self.backups.doors;
        let (known, now) = (doors.kept.now(), doors.clock.now());
        let none_in = |folder: String| Cause::BackupNoneInFolder { folder };
        let folder = known.folder.as_ref().map(|folder| folder.path.display().to_string());
        changes.extend(match known.folder_without_any() {
            Some(folder) => Some(Change::Found(none_in(folder))),
            None => folder.map(none_in).map(Change::Solved),
        });
        if is_offer_due(&known, now) {
            let offered = doors.kept.change(|kept| kept.offered = Some(BackupInstant::of(now)));
            if offered.is_ok() {
                // One that a person closed last month is another one now.
                changes.push(Change::Solved(Cause::RecoveryKeyTest));
                changes.push(Change::Found(Cause::RecoveryKeyTest));
            }
        }
        changes
    }

    /// Try the folder of the configuration again, and tell while it cannot be used (BKP-1.7): the backups go on to the
    /// earlier one, if there is one.
    fn look_at_chosen(&mut self) -> Vec<Change> {
        let wanted = self.wanted.now();
        if wanted != self.seen {
            // A person has just chosen another one.
            self.chosen = wanted.clone().map(Chosen::new);
            self.seen = wanted;
        }
        let Some(chosen) = &mut self.chosen else {
            return Vec::new();
        };
        let followed = self.backups.doors.follow_configuration(chosen);
        let folder = chosen.folder.display().to_string();
        let is_waiting = followed == Followed::SeenAtTheNextStart;
        self.waits_for_a_start.store(is_waiting, Ordering::SeqCst);
        let absent = Cause::BackupFolderAbsent { folder };
        if followed == Followed::InUse {
            self.chosen = None;
            vec![Change::Solved(absent)]
        } else {
            vec![Change::Found(absent)]
        }
    }

    /// Make one for `actor`: its changes of the notices, and why it failed.
    fn make(&self, actor: &Actor, limit: Option<Limit>) -> Done {
        // The task has the name by which a person already knows it.
        let doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        let task = doing.as_ref().map(|work| work.task);
        drop(doing);
        let engine = task.map_or_else(|| self.engine.clone(), |task| engine_of(&self.engine, task));
        let mut waits = 0;
        while waits < WAITS {
            // Asked before each try: another task, or a computer that slept, may have taken the night.
            let late = limit.filter(|limit| self.backups.doors.clock.now() > limit.until);
            if let Some(Limit { next, .. }) = late {
                return (vec![Change::Happened(Cause::BackupMissed { next })], Some(busy()));
            }
            let made = self.backups.make(&engine, actor.clone());
            let pause = match made {
                Err(NotMade::Held) => HELD,
                Err(NotMade::Busy) => {
                    waits += 1;
                    ASK_AGAIN
                }
                made => return (told_of(&self.backups, &made), made.err().map(NotMade::into_failure)),
            };
            if !self.waits(pause) {
                return (Vec::new(), Some(busy()));
            }
        }
        let changes = told_of(&self.backups, &Err(NotMade::Failed(busy())));
        (changes, Some(busy()))
    }

    /// Wait for `pause`. Whether `ornis` goes on.
    fn waits(&self, pause: Duration) -> bool {
        let mut left = pause;
        while !left.is_zero() && !self.is_ending.load(Ordering::SeqCst) {
            let step = left.min(HEARD);
            std::thread::sleep(step);
            left -= step;
        }
        !self.is_ending.load(Ordering::SeqCst)
    }

    /// Make the one that the console began. It never waits for another task: its person was told that it began.
    fn make_told(&self, actor: Actor, task: TaskIdentifier, tell: Tell) -> Vec<Change> {
        let made = self.backups.make(&engine_of(&self.engine, task), actor);
        tell(&made);
        told_of(&self.backups, &made)
    }

    fn follow(&self, order: Order) -> Vec<Change> {
        let (changes, failure) = match order {
            Order::Told(actor, task, tell) => (self.make_told(actor, task, tell), None),
            Order::Backup(actor, limit) => self.make(&actor, limit),
            Order::Test => {
                let tested = self.backups.test(None);
                (told_of_test(&tested, false), tested.err().map(NotTested::into_failure))
            }
        };
        let now = self.backups.doors.clock.now();
        if let Some(work) = self.doing.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            work.ended.get_or_insert((now, failure));
        }
        self.is_busy.store(false, Ordering::SeqCst);
        changes
    }
}

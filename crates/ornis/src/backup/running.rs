//! The backups while the program runs: when each piece of their work is due (PRC-4), and what does it, in a thread of its
//! own because it takes long.

use super::kept::{Backups as Known, Ended, KeptBackup};
use super::making::{Backups, NotMade};
use super::testing::NotTested;
use crate::network::Change;
use crate::state::State;
use ornis_backup::BackupInstant;
use ornis_clock::{HourOfDay, Zone};
use ornis_notices::Cause;
use ornis_record::Actor;
use ornis_schedule::{ASK_AGAIN, Decision, Memory, QuietTime, Work, decide};
use ornis_task::{Engine, Failure};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, SystemTime};

/// The restore test, every week.
const TEST: Work = Work {
    identifier: "restore-test",
    pauses: false,
    every_days: 7,
};
/// The start of `ornis` that lets it see a folder, at most once on one day.
const START_AGAIN: Work = Work {
    identifier: "folder-start",
    pauses: false,
    every_days: 1,
};
/// How often a person is asked to try the recovery key (BKP-3.2).
const MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How many times a backup waits a minute for another task before it is told as failed.
const WAITS: usize = 15;

/// What the thread is asked for.
enum Order {
    /// A backup for this actor.
    Backup(Actor),
    /// The test of the week.
    Test,
}

/// What a backup says in the notices.
pub fn told_of(backups: &Backups, made: &Result<KeptBackup, NotMade>) -> Vec<Change> {
    let absent = |folder: String| Cause::BackupFolderAbsent { folder };
    let known = backups.doors.kept.now();
    let folder = known.folder.map(|folder| folder.path.display().to_string());
    match made {
        Err(NotMade::NotReady | NotMade::Busy) => Vec::new(),
        Err(NotMade::Failed(failure)) => {
            let is_absent = failure.key() == Some(ornis_catalog::ErrorKey::BACKUP_FOLDER_ABSENT);
            let cause = folder.filter(|_| is_absent).map_or(Cause::BackupFailed, absent);
            vec![Change::Happened(cause)]
        }
        Ok(made) => {
            let mut changes = vec![
                Change::Solved(Cause::BackupFailed),
                Change::Solved(Cause::BackupMissed {
                    next: SystemTime::UNIX_EPOCH,
                }),
            ];
            // Those of every folder: the one before is no longer used.
            let folders = known.backups.iter().map(|backup| backup.folder.display().to_string());
            changes.extend(folders.chain(folder).map(absent).map(Change::Solved));
            changes.push(if backups.is_room_low(made) {
                Change::Found(Cause::BackupRoomLow)
            } else {
                Change::Solved(Cause::BackupRoomLow)
            });
            changes
        }
    }
}

/// What a test says in the notices.
pub fn told_of_test(tested: &Result<(), NotTested>, is_with_recovery: bool) -> Vec<Change> {
    match tested {
        Ok(()) => {
            let recovery = is_with_recovery.then_some(Change::Solved(Cause::RecoveryKeyTest));
            [Change::Solved(Cause::RestoreTestFailed)]
                .into_iter()
                .chain(recovery)
                .collect()
        }
        Err(NotTested::NoBackup | NotTested::WrongKey) => Vec::new(),
        Err(NotTested::Failed(_)) => vec![Change::Happened(Cause::RestoreTestFailed)],
    }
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

/// What the thread has.
struct Worker {
    backups: Backups,
    engine: Engine,
    is_busy: Arc<AtomicBool>,
}

impl Worker {
    /// What is due whatever is asked: the services of a pause that ended, and the notices of the folder and of the key.
    fn look(&self) -> Vec<Change> {
        let doors = &self.backups.doors;
        doors.start_paused();
        let (known, now) = (doors.kept.now(), doors.clock.now());
        let none_in = |folder: String| Cause::BackupNoneInFolder { folder };
        let folder = known.folder.as_ref().map(|folder| folder.path.display().to_string());
        let mut changes: Vec<Change> = match known.folder_without_any() {
            Some(folder) => vec![Change::Found(none_in(folder))],
            None => folder.map(none_in).map(Change::Solved).into_iter().collect(),
        };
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

    fn make(&self, actor: &Actor) -> Vec<Change> {
        for _ in 0..WAITS {
            let made = self.backups.make(&self.engine, actor.clone());
            if made != Err(NotMade::Busy) {
                return told_of(&self.backups, &made);
            }
            std::thread::sleep(ASK_AGAIN);
        }
        let busy = Failure::Disk(ornis_durable::DiskError::Refused);
        told_of(&self.backups, &Err(NotMade::Failed(busy)))
    }

    fn follow(&self, order: Order) -> Vec<Change> {
        let changes = match order {
            Order::Backup(actor) => self.make(&actor),
            Order::Test => told_of_test(&self.backups.test(None), false),
        };
        self.is_busy.store(false, Ordering::SeqCst);
        changes
    }
}

/// The backups in their thread. When this is dropped the thread ends, without a wait for a backup that goes on: the next
/// start undoes it.
pub struct RunningBackups {
    /// What makes and tests them.
    pub backups: Backups,
    hour: HourOfDay,
    pauses: bool,
    orders: Sender<Order>,
    changes: Receiver<Vec<Change>>,
    is_busy: Arc<AtomicBool>,
}

impl RunningBackups {
    /// Follow the backups at the quiet `hour`, with the tasks that `engine` runs, in the folder `chosen` of the
    /// configuration. Without a thread nobody makes them, and the services go on.
    pub fn start(
        backups: Backups,
        engine: Engine,
        (hour, chosen): (HourOfDay, Option<PathBuf>),
        state: &mut State,
        zone: &Zone,
    ) -> std::io::Result<Self> {
        let is_busy = Arc::new(AtomicBool::new(false));
        let ((orders, ordered), (changes, changed)) = (channel(), channel());
        let worker = Worker {
            backups: backups.clone(),
            engine,
            is_busy: is_busy.clone(),
        };
        let go_on = move || {
            while changes.send(worker.look()).is_ok() {
                match ordered.recv_timeout(ASK_AGAIN) {
                    Ok(order) => {
                        if changes.send(worker.follow(order)).is_err() {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        };
        let running = Self {
            pauses: backups.doors.plan().is_some_and(|plan| plan.pauses()),
            backups,
            hour,
            orders,
            changes: changed,
            is_busy,
        };
        let now = running.backups.doors.clock.now();
        if chosen.is_some_and(|chosen| running.backups.doors.follow_configuration(&chosen)) {
            running.start_again(state, now, QuietTime { hour, zone });
        }
        std::thread::Builder::new().name("backups".to_owned()).spawn(go_on)?;
        Ok(running)
    }

    /// The work of the backups (PRC-4.2): one that pauses never runs by day.
    const fn work(&self) -> Work {
        Work {
            identifier: "backup",
            pauses: self.pauses,
            every_days: 1,
        }
    }

    /// Start `ornis` again to see a folder, when it did not today. Whether it does.
    fn start_again(&self, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) -> bool {
        let last = state.memory.of(&START_AGAIN, now, quiet).last_run;
        if last.is_some_and(|last| last.date == quiet.zone.local(now).0) {
            return false;
        }
        state.memory.ran(&START_AGAIN, now, quiet);
        // Without this on the disk it could start again for ever.
        let is_kept = state.memory.keep(state.disk.as_ref()).is_ok();
        if is_kept {
            self.backups.doors.start_ornis_again();
        }
        is_kept
    }

    /// Make a backup now (BKP-1.2), for `actor`. Whether it begins: not while another one, or a test, goes on.
    pub fn make_now(&self, actor: Actor) -> bool {
        self.order(Order::Backup(actor))
    }

    fn order(&self, order: Order) -> bool {
        let is_free = !self.is_busy.swap(true, Ordering::SeqCst);
        is_free && self.orders.send(order).is_ok()
    }

    /// Change the notices of `state` with what the thread did, and begin what is due at `now`.
    pub fn follow(&self, state: &mut State, now: SystemTime, zone: &Zone) {
        for change in self.changes.try_iter().flatten() {
            change.apply(&mut state.board, now);
        }
        // Before a folder is chosen nothing is due, and nothing is missed.
        if self.backups.doors.kept.now().folder.is_none() {
            return;
        }
        let quiet = QuietTime { hour: self.hour, zone };
        let before = state.memory.clone();
        let is_busy = self.is_busy.load(Ordering::SeqCst);
        if self.is_due(&self.work(), state, now, quiet) && !is_busy && !self.waits_for_folder(state, now, quiet) {
            state.memory.ran(&self.work(), now, quiet);
            self.make_now(Actor::ORNIS);
        }
        // The backup of tonight first: it is the one that is tested.
        let is_busy = self.is_busy.load(Ordering::SeqCst);
        if self.is_due(&TEST, state, now, quiet) && !is_busy && self.backups.doors.kept.now().last_good().is_some() {
            state.memory.ran(&TEST, now, quiet);
            self.order(Order::Test);
        }
        if state.memory != before {
            // On a full disk it is only in the memory until the next change.
            let _kept = state.memory.keep(state.disk.as_ref());
        }
    }

    /// Whether `ornis` starts again first, because the disk of the folder was not there at its start.
    fn waits_for_folder(&self, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) -> bool {
        let doors = &self.backups.doors;
        doors.sees_folders_at_its_start() && doors.folder().is_err() && self.start_again(state, now, quiet)
    }

    /// Whether `work` runs now; what it missed is told once (PRC-4.2).
    fn is_due(&self, work: &Work, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) -> bool {
        let remembered = state.memory.of(work, now, quiet);
        let (is_now, next, missed) = match decide(work, &remembered, now, quiet) {
            Decision::Run { missed_days } => (true, now, missed_days),
            Decision::Wait { until, missed_days } => (false, until, missed_days),
        };
        if missed > 0 {
            state.board.happened(Cause::BackupMissed { next }, missed, now);
            if !is_now {
                Memory::told(&mut state.memory, work, now, quiet);
            }
        }
        is_now
    }
}

//! The backups while the program runs: when each piece of their work is due (PRC-4).

use super::choosing::{Chosen, Followed, WantedFolder};
use super::making::Backups;
use super::worker::{Limit, Order, Tell, Worker};
use crate::network::Change;
use crate::state::State;
use ornis_clock::{HourOfDay, Zone};
use ornis_notices::Cause;
use ornis_random::TaskIdentifier;
use ornis_record::Actor;
use ornis_schedule::{Decision, LATEST_START, Memory, QuietTime, Work as Due, decide};
use ornis_task::{Engine, Failure};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::SystemTime;

/// The restore test, every week.
const TEST: Due = Due {
    identifier: "restore-test",
    pauses: false,
    every_days: 7,
};
/// The start of `ornis` that lets it see a folder, at most once on one day, and never by day.
const START_AGAIN: Due = Due {
    identifier: "folder-start",
    pauses: true,
    every_days: 1,
};
/// The start of `ornis` after the folder in use was allowed again, which is no work of its own.
const REPAIRED: Due = Due {
    identifier: "folder-repaired",
    pauses: false,
    every_days: 1,
};

/// The backups in their thread. When this is dropped the thread ends, without a wait for a backup that goes on: the next
/// start undoes it.
pub struct RunningBackups {
    /// What makes and tests them.
    pub backups: Backups,
    hour: HourOfDay,
    pauses: bool,
    /// The folder of the configuration.
    chosen: WantedFolder,
    orders: Arc<Sender<Order>>,
    changes: Receiver<Vec<Change>>,
    is_busy: Arc<AtomicBool>,
    doing: Doing,
    waits_for_a_start: Arc<AtomicBool>,
    /// The same for the folder of the seals, which has no work of its own that starts `ornis` again.
    seals_wait: AtomicBool,
    /// Whether it ends.
    is_ending: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Makes a backup when the console asks. It keeps nothing alive: once the backups are followed no more, it makes none.
#[derive(Clone)]
pub struct Maker {
    /// The folder that the configuration says.
    pub wanted: WantedFolder,
    orders: Weak<Sender<Order>>,
    is_busy: Arc<AtomicBool>,
    doing: Doing,
}

/// Something that the thread does or did, and that no console began.
#[derive(Clone, Debug)]
pub struct Work {
    /// Its identifier.
    pub task: TaskIdentifier,
    /// Its kind, as the console writes it.
    pub kind: &'static str,
    /// Who asked for it.
    pub by: Actor,
    /// When.
    pub started: SystemTime,
    /// When it ended, and why it failed.
    pub ended: Option<(SystemTime, Option<Failure>)>,
}

/// What the thread does now, or did the last.
pub(super) type Doing = Arc<Mutex<Option<Work>>>;

impl Maker {
    /// What the thread does for the schedule: also the test of the week, which has no journal.
    pub fn doing(&self) -> Option<(TaskIdentifier, &'static str)> {
        let doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        let work = doing.as_ref().filter(|work| work.ended.is_none())?;
        Some((work.task, work.kind))
    }

    /// The same, or the last thing that it did, when its identifier is `task`.
    pub fn work(&self, task: &str) -> Option<Work> {
        let doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        doing.clone().filter(|work| work.task.to_string() == task)
    }

    /// Make a backup now for `actor`, whose task has the identifier `task`, and `tell` its end. Whether it begins: not while
    /// another one, or a test, goes on.
    pub fn make(&self, actor: Actor, task: TaskIdentifier, tell: Tell) -> bool {
        let Some(orders) = self.orders.upgrade() else {
            return false;
        };
        let is_free = !self.is_busy.swap(true, Ordering::SeqCst);
        is_free && orders.send(Order::Told(actor, task, tell)).is_ok()
    }
}

impl RunningBackups {
    /// What makes a backup for the console.
    pub fn maker(&self) -> Maker {
        Maker {
            wanted: self.chosen.clone(),
            orders: Arc::downgrade(&self.orders),
            is_busy: self.is_busy.clone(),
            doing: self.doing.clone(),
        }
    }

    /// Follow the backups at the quiet `hour`, with the tasks that `engine` runs, in the folder `chosen` of the
    /// configuration. Without a thread nobody makes them, and the services go on.
    pub fn start(
        backups: Backups,
        engine: Engine,
        (hour, chosen): (HourOfDay, Option<PathBuf>),
        state: &mut State,
        zone: &Zone,
    ) -> std::io::Result<Self> {
        let flag = || Arc::new(AtomicBool::new(false));
        let (is_busy, waits_for_a_start, is_ending) = (flag(), flag(), flag());
        let doing = Doing::default();
        let ((orders, ordered), (changes, changed)) = (channel(), channel());
        let wanted = WantedFolder::new(chosen.clone());
        let mut chosen = chosen.map(Chosen::new);
        let mut running = Self {
            pauses: backups.doors.plan().is_some_and(|plan| plan.pauses()),
            chosen: wanted.clone(),
            backups: backups.clone(),
            hour,
            orders: Arc::new(orders),
            changes: changed,
            is_busy: is_busy.clone(),
            doing: doing.clone(),
            waits_for_a_start: waits_for_a_start.clone(),
            seals_wait: AtomicBool::new(false),
            is_ending: is_ending.clone(),
            thread: None,
        };
        let now = running.backups.doors.clock.now();
        running.remember_repair(state, chosen.as_mut());
        let followed = chosen.as_mut().map(|chosen| backups.doors.follow_configuration(chosen));
        if followed == Some(Followed::SeenAtTheNextStart) {
            // A person has just chosen it, or a cut left it without its permission.
            running.waits_for_a_start.store(true, Ordering::SeqCst);
            running.start_again(state, now, QuietTime { hour, zone });
        }
        let worker = Worker {
            backups,
            engine,
            is_busy,
            doing,
            seen: wanted.now(),
            wanted,
            chosen,
            waits_for_a_start,
            is_ending,
        };
        let go_on = move || worker.go_on(&ordered, &changes);
        running.thread = Some(std::thread::Builder::new().name("backups".to_owned()).spawn(go_on)?);
        Ok(running)
    }

    /// The work of the backups (PRC-4.2): one that pauses never runs by day.
    const fn work(&self) -> Due {
        Due {
            identifier: "backup",
            pauses: self.pauses,
            every_days: 1,
        }
    }

    /// Whether the folder in use is that of the configuration.
    fn is_wanted_in_use(&self) -> bool {
        let in_use = self.backups.doors.kept.now().folder.map(|folder| folder.path);
        in_use.is_some() && in_use == self.chosen.now()
    }

    /// Say in `chosen` whether `ornis` started again for it before. What was tried is forgotten once `ornis` may write in the folder in
    /// use, or another one is wanted.
    fn remember_repair(&self, state: &mut State, chosen: Option<&mut Chosen>) {
        if !self.is_wanted_in_use() || self.backups.doors.write_in_use().is_ok() {
            state.memory.forget(&REPAIRED);
        }
        if let Some(chosen) = chosen {
            chosen.was_repaired = state.memory.knows(&REPAIRED);
        }
    }

    /// Start `ornis` again to see a folder, when it did not today and no task runs. Whether it does.
    fn start_again(&self, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) -> bool {
        let last = state.memory.of(&START_AGAIN, now, quiet).last_run;
        if last.is_some_and(|last| last.date == quiet.zone.local(now).0) || self.backups.doors.has_a_task() {
            return false;
        }
        state.memory.ran(&START_AGAIN, now, quiet);
        if self.waits_for_a_start.load(Ordering::SeqCst) && self.is_wanted_in_use() {
            state.memory.ran(&REPAIRED, now, quiet);
        }
        // Without this on the disk it could start again for ever.
        let is_kept = state.memory.keep(state.disk.as_ref()).is_ok();
        if is_kept {
            self.backups.doors.start_ornis_again();
        }
        is_kept
    }

    /// Make a backup now (BKP-1.2), for `actor`. Whether it begins: not while another one, or a test, goes on.
    pub fn make_now(&self, actor: Actor) -> bool {
        self.order(Order::Backup(actor, None))
    }

    /// Whether the folder of the seals waits until `ornis` starts again.
    pub fn start_for_the_seals(&self, waits: bool) {
        self.seals_wait.store(waits, Ordering::SeqCst);
    }

    /// End its thread, and wait for the backup or the test that goes on. One that waits for another task is not begun.
    pub fn end(self) {
        self.is_ending.store(true, Ordering::SeqCst);
        drop((self.orders, self.changes));
        let _ended = self.thread.map(JoinHandle::join);
    }

    fn order(&self, order: Order) -> bool {
        let is_free = !self.is_busy.swap(true, Ordering::SeqCst);
        if !is_free {
            return false;
        }
        let (kind, by) = match &order {
            Order::Test => ("restore_test", Actor::ORNIS),
            Order::Backup(actor, _) | Order::Told(actor, ..) => ("backup", actor.clone()),
        };
        let doors = &self.backups.doors;
        let work = TaskIdentifier::draw(doors.randomness.as_ref()).map(|task| Work {
            task,
            kind,
            by,
            started: doors.clock.now(),
            ended: None,
        });
        *self.doing.lock().unwrap_or_else(PoisonError::into_inner) = work.ok();
        self.orders.send(order).is_ok()
    }

    fn is_free(&self) -> bool {
        !self.is_busy.load(Ordering::SeqCst)
    }

    /// Change the notices of `state` with what the thread did, and begin what is due at `now`.
    pub fn follow(&self, state: &mut State, now: SystemTime, zone: &Zone) {
        for change in self.changes.try_iter().flatten() {
            change.apply(&mut state.board, now);
        }
        let in_use = self.backups.doors.kept.now().folder;
        let in_use = in_use.map(|folder| folder.path.display().to_string());
        let wanted = self.chosen.now().map(|folder| folder.display().to_string());
        let folders: Vec<String> = in_use.iter().chain(&wanted).cloned().collect();
        state.board.keep_only_backup_folders(&folders);
        let quiet = QuietTime { hour: self.hour, zone };
        let before = state.memory.clone();
        // Nothing else begins with a start of `ornis`; and before a folder is chosen nothing is due, and nothing is missed.
        if !self.starts_to_see(state, now, quiet)
            && let Some(folder) = in_use
        {
            self.begin_backup(state, now, quiet);
            self.begin_test(state, now, quiet, folder);
        }
        if state.memory != before {
            // On a full disk it is only in the memory until the next change.
            let _kept = state.memory.keep(state.disk.as_ref());
        }
    }

    /// Whether `ornis` starts again now, because it sees a folder only then: that of the configuration, or the one in use
    /// when its backup is due. Only at the quiet hour (BKP-1.7), which is looked at each time so that it is known when it
    /// comes: a backup that runs late, by day, says that its folder is absent.
    fn starts_to_see(&self, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) -> bool {
        let remembered = state.memory.of(&START_AGAIN, now, quiet);
        let is_the_hour = matches!(decide(&START_AGAIN, &remembered, now, quiet), Decision::Run { .. });
        if !is_the_hour || !self.is_free() {
            return false;
        }
        let doors = &self.backups.doors;
        let mut is_hidden = || {
            let in_use = doors.kept.now().folder;
            let is_hidden = in_use.is_some_and(|folder| doors.sees_a_disk_at_its_start(&folder.path));
            is_hidden && Self::due(&self.work(), state, now, quiet).is_some() && doors.folder().is_err()
        };
        let for_the_seals = self.seals_wait.load(Ordering::SeqCst) && doors.sees_folders_at_its_start();
        let is_needed = self.waits_for_a_start.load(Ordering::SeqCst) || for_the_seals || is_hidden();
        is_needed && self.start_again(state, now, quiet)
    }

    /// Begin the backup of the night when it is due.
    fn begin_backup(&self, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) {
        let work = self.work();
        let Some(missed) = Self::due(&work, state, now, quiet).filter(|_| self.is_free()) else {
            return;
        };
        if missed > 0 {
            state.board.happened(Cause::BackupMissed { next: now }, missed, now);
        }
        state.memory.ran(&work, now, quiet);
        let limit = self.pauses.then(|| limit_of(now, quiet));
        self.order(Order::Backup(Actor::ORNIS, limit));
    }

    /// Begin the test of the week when it is due, after the backup of tonight, which is the one that is tested. Without its
    /// `folder` it waits.
    fn begin_test(&self, state: &mut State, now: SystemTime, quiet: QuietTime<'_>, folder: String) {
        let doors = &self.backups.doors;
        let is_due = Self::due(&TEST, state, now, quiet).is_some() && self.is_free();
        if !is_due || doors.kept.now().last_good().is_none() {
            return;
        }
        if doors.folder().is_err() {
            state.board.found(Cause::BackupFolderAbsent { folder }, now);
            return;
        }
        state.memory.ran(&TEST, now, quiet);
        self.order(Order::Test);
    }

    /// The days that `work` missed, when it runs now; what it missed while it waits is told once (PRC-4.2).
    fn due(work: &Due, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) -> Option<u32> {
        let remembered = state.memory.of(work, now, quiet);
        match decide(work, &remembered, now, quiet) {
            Decision::Run { missed_days } => Some(missed_days),
            Decision::Wait { until, missed_days } => {
                if missed_days > 0 {
                    let cause = Cause::BackupMissed { next: until };
                    state.board.happened(cause, missed_days, now);
                    Memory::told(&mut state.memory, work, now, quiet);
                }
                None
            }
        }
    }
}

/// Until when the work of the last quiet hour before `now` may begin.
fn limit_of(now: SystemTime, quiet: QuietTime<'_>) -> Limit {
    let today = quiet.zone.local(now).0;
    let on = |days: i32| quiet.zone.instant(today.plus_days(days), quiet.hour);
    let (last, next) = if on(0) > now { (on(-1), on(0)) } else { (on(0), on(1)) };
    Limit {
        until: last + LATEST_START,
        next,
    }
}

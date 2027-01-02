//! The outside copy while the program runs (BKP-4.7): when it is made, and what the notices say of it.

use super::copying::{Copies, Kind};
use super::wishes::Unwanted;
use crate::state::State;
use ornis_clock::{HourOfDay, Monotonic, Zone};
use ornis_configuration::OutsideCopy;
use ornis_durable::{Disk, DiskError, FileName};
use ornis_notices::Cause;
use ornis_record::{Action, Entry, Outcome};
use ornis_schedule::{Decision, QuietTime, Work, decide};
use ornis_task::{JOURNAL_FILE, LOCK_FILE};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// The copy of every day.
const DAILY: Work = Work {
    identifier: "outside-copy",
    pauses: false,
    every_days: 1,
};
/// When it last worked, which is no work of its own.
const WORKED: Work = Work {
    identifier: "outside-copy-worked",
    pauses: false,
    every_days: 1,
};
/// When its folder was given the permission again without a good copy since, which is no work of its own either.
const REPAIRED: Work = Work {
    identifier: "outside-copy-repaired",
    pauses: false,
    every_days: 1,
};
/// How long without any before a notice [Default].
const LONGEST_WITHOUT: Duration = Duration::from_secs(3 * 24 * 60 * 60);
/// How long after a failure it is tried again.
const AGAIN: Duration = Duration::from_secs(60 * 60);

/// What the thread did.
struct Copied {
    is_good: bool,
    /// When its folder was given the permission again: whether `ornis` has to start again to write in it.
    repaired: Option<bool>,
}

/// The outside copy of now, which a person may change while the program runs. Its copies are the same.
#[derive(Clone, Default)]
pub struct CopyInUse(Arc<Mutex<InUse>>);

#[derive(Default)]
struct InUse {
    copies: Option<Copies>,
    /// When the last one was kept outside, as `schedule.json` has it.
    last: Option<SystemTime>,
    /// Whether a person has just chosen it, and that instant is not in the file yet.
    is_new: bool,
    /// Whether `ornis` writes in its folder only once it starts again.
    waits_for_a_start: bool,
}

impl CopyInUse {
    fn in_use(&self) -> MutexGuard<'_, InUse> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The one of now.
    pub fn now(&self) -> Option<Copies> {
        self.in_use().copies.clone()
    }

    /// When the last one was kept outside; `None` for a choice that has kept none (BKP-4.7).
    pub fn last(&self) -> Option<SystemTime> {
        self.in_use().last
    }

    /// Follow `copies` from now on, or none. `first` is the instant of the one that was made to try them.
    pub fn set(&self, copies: Option<Copies>, first: Option<SystemTime>) {
        let is_folder = matches!(&copies, Some(copies) if matches!(copies.kind, Kind::Folder(_)));
        *self.in_use() = InUse {
            copies,
            last: first,
            is_new: true,
            waits_for_a_start: is_folder && first.is_none(),
        };
    }

    /// What the file has of the last one, unless a person has just chosen another.
    fn follow(&self, last: Option<SystemTime>) {
        let mut in_use = self.in_use();
        if !in_use.is_new {
            in_use.last = last;
        }
    }

    /// Whether `ornis` has to start again to write in its folder.
    fn waits_for_a_start(&self) -> bool {
        self.in_use().waits_for_a_start
    }

    /// Its folder took no copy: give it the permission again, which a cut may have left with another one. Not beside a task, such as the
    /// choice of another folder, which gives it too. What came of it; `None` when it was not tried.
    fn repair(&self, copies: &Copies) -> Option<Copied> {
        let _alone = copies.doors.state.lock(&FileName::new(LOCK_FILE)?).ok()??;
        self.now().filter(|now| now.kind == copies.kind)?;
        let is_allowed = copies.doors.allow_again(Some(&copies.kind));
        let copied = copies.copy();
        let waits = copied.as_ref().is_err_and(|error| copies.waits_for_a_start(*error));
        Some(Copied {
            is_good: copied.is_ok(),
            // One that the updater did not give is no repair: its disk may be out, and nothing starts again for it.
            repaired: is_allowed.then_some(waits),
        })
    }

    /// Take the choice that a person has just made: the instant of its first copy.
    fn take_new(&self) -> Option<Option<SystemTime>> {
        let mut in_use = self.in_use();
        std::mem::take(&mut in_use.is_new).then_some(in_use.last)
    }
}

/// The outside copy, followed by the program.
pub struct RunningSeals {
    unwanted: Unwanted,
    copies: CopyInUse,
    hour: HourOfDay,
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    results: (Sender<Copied>, Receiver<Copied>),
    is_busy: bool,
    /// The last entry of the record that was looked at.
    seen: u64,
    /// When it is tried again after a failure, on the clock of the waits.
    again: Option<Duration>,
}

/// Whether the copy does not wait for the night after `entry` (BKP-4.7).
fn is_urgent(entry: &Entry) -> bool {
    let is_done = entry.target.known.outcome() != Some(Outcome::Undone);
    let action = entry.action.known();
    is_done && matches!(action, Some(Action::Rescue | Action::Restore | Action::KeyRotated))
}

/// Whether a task runs now; what cannot be known counts as one. A backup copies the record first and then the rest of the state
/// folder: a stamp of an entry that came meanwhile would say, after a restore, that the record was altered.
fn has_a_task(state: &dyn Disk) -> bool {
    let journal = FileName::new(JOURNAL_FILE).ok_or(DiskError::Refused);
    !matches!(journal.and_then(|journal| state.reader(&journal)), Ok(None))
}

impl RunningSeals {
    /// Follow `copies`, those of what was `chosen`, at the quiet `hour`.
    pub fn new(
        chosen: Option<OutsideCopy>,
        copies: Option<Copies>,
        hour: HourOfDay,
        monotonic: Arc<dyn Monotonic + Send + Sync>,
    ) -> Self {
        let last = copies.as_ref().and_then(Copies::last);
        // A folder that has not the last head is tried at the start: a cut may have left its permission with another one.
        let is_behind = |copies: &Copies| matches!(copies.kind, Kind::Folder(_)) && last != Some(copies.head());
        let is_tried = last.is_none() || copies.as_ref().is_some_and(is_behind);
        Self {
            unwanted: Unwanted::of(chosen),
            // One that never was is made now, as when a person turns it on.
            again: is_tried.then_some(Duration::ZERO),
            seen: last.unwrap_or(0),
            copies: CopyInUse(Arc::new(Mutex::new(InUse {
                copies,
                ..InUse::default()
            }))),
            hour,
            monotonic,
            results: channel(),
            is_busy: false,
        }
    }

    /// Whether `ornis` has to start again to write in the folder that was chosen.
    pub fn waits_for_a_start(&self) -> bool {
        self.copies.waits_for_a_start()
    }

    /// What says whether nobody wants it, for whoever changes that.
    pub fn unwanted(&self) -> Unwanted {
        self.unwanted.clone()
    }

    /// What is copied, for whoever changes that.
    pub fn in_use(&self) -> CopyInUse {
        self.copies.clone()
    }

    /// Change the notices of `state` with what was done, and begin what is due at `now`.
    pub fn follow(&mut self, state: &mut State, now: SystemTime, zone: &Zone) {
        let before = state.memory.clone();
        let copies = self.copies.now();
        let is_missing = copies.is_none() && !self.unwanted.is_so();
        if is_missing {
            state.board.found(Cause::OutsideCopy, now);
        } else {
            state.board.solved(&Cause::OutsideCopy);
        }
        let quiet = QuietTime { hour: self.hour, zone };
        if let Some(first) = self.copies.take_new() {
            // What the earlier choice kept is not of this one.
            state.memory.forget(&WORKED);
            state.memory.forget(&REPAIRED);
            if let Some(first) = first {
                state.memory.ran(&WORKED, first, quiet);
            }
        }
        if let Some(copies) = copies {
            self.take_results(state, now, quiet);
            self.begin_what_is_due(&copies, state, now, quiet);
            Self::tell(state, now, quiet);
            let last = state.memory.of(&WORKED, now, quiet).last_run;
            self.copies.follow(last.map(|last| last.instant));
        } else {
            state.memory.forget(&DAILY);
            state.memory.forget(&WORKED);
            state.memory.forget(&REPAIRED);
            state.board.solved(&Cause::OutsideCopyStopped { since: now });
        }
        if state.memory != before {
            // On a full disk it is only in the memory until the next change.
            let _kept = state.memory.keep(state.disk.as_ref());
        }
    }

    /// What the thread did since the last time.
    fn take_results(&mut self, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) {
        for copied in self.results.1.try_iter() {
            self.is_busy = false;
            // It is kept before `ornis` starts again for it, and then it is not tried a second time.
            if let Some(waits) = copied.repaired {
                state.memory.ran(&REPAIRED, now, quiet);
                self.copies.in_use().waits_for_a_start = waits;
            }
            if copied.is_good {
                state.memory.ran(&WORKED, now, quiet);
                state.memory.forget(&REPAIRED);
            } else {
                self.again = Some(self.monotonic.elapsed() + AGAIN);
            }
        }
    }

    /// Whether something happened that is copied at once.
    fn has_urgent(&mut self, copies: &Copies) -> bool {
        let record = copies.doors.record.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, _) = record.head();
        // A record that a restore brought has fewer entries.
        let first = if self.seen > last { 1 } else { self.seen + 1 };
        let entries = if last == self.seen {
            Ok(Vec::new())
        } else {
            record.read(first, usize::MAX)
        };
        let Ok(entries) = entries else { return false };
        self.seen = last;
        entries.iter().any(is_urgent)
    }

    fn begin_what_is_due(&mut self, copies: &Copies, state: &mut State, now: SystemTime, quiet: QuietTime<'_>) {
        let is_urgent = self.has_urgent(copies);
        let remembered = state.memory.of(&DAILY, now, quiet);
        let is_the_hour = matches!(decide(&DAILY, &remembered, now, quiet), Decision::Run { .. });
        if is_the_hour {
            state.memory.ran(&DAILY, now, quiet);
        }
        let is_again = self.again.is_some_and(|again| self.monotonic.elapsed() >= again);
        if !is_urgent && !is_the_hour && !is_again {
            return;
        }
        if is_the_hour && !is_urgent && !is_again && copies.last() == Some(copies.head()) {
            // Nothing new: the last copy is still whole.
            state.memory.ran(&WORKED, now, quiet);
            return;
        }
        if self.is_busy || has_a_task(state.disk.as_ref()) {
            // The one that goes on began before.
            self.again = Some(self.monotonic.elapsed());
            return;
        }
        self.again = None;
        self.begin(copies.clone(), !state.memory.knows(&REPAIRED));
    }

    /// Copy in a thread, because a service may take long to answer. Its folder is given the permission again when it `may_repair`.
    fn begin(&mut self, copies: Copies, may_repair: bool) {
        let (results, in_use) = (self.results.0.clone(), self.copies.clone());
        let copying = move || {
            let copied = copies.copy();
            let is_lost = may_repair && copied.as_ref().is_err_and(|error| copies.has_no_permission(*error));
            let repaired = is_lost.then(|| in_use.repair(&copies)).flatten();
            let copied = repaired.unwrap_or(Copied {
                is_good: copied.is_ok(),
                repaired: None,
            });
            drop(results.send(copied));
        };
        let started = std::thread::Builder::new().name("seals".to_owned()).spawn(copying);
        self.is_busy = started.is_ok();
        if !self.is_busy {
            self.again = Some(self.monotonic.elapsed() + AGAIN);
        }
    }

    /// Tell when there was none for too long, since the last one or since it was turned on.
    fn tell(state: &mut State, now: SystemTime, quiet: QuietTime<'_>) {
        let remembered = state.memory.of(&WORKED, now, quiet);
        let since = remembered.last_run.map_or(remembered.settled, |last| last.instant);
        let cause = Cause::OutsideCopyStopped { since };
        if now
            .duration_since(since)
            .is_ok_and(|without| without >= LONGEST_WITHOUT)
        {
            state.board.found(cause, now);
        } else {
            state.board.solved(&cause);
        }
    }
}

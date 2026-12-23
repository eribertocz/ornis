//! The engine: the lock, the checks and the steps of a new task.

use crate::assistant::Assistant;
use crate::failure::{Failure, Running, TaskError};
use crate::hold::{HOLD_FILE, Hold};
use crate::journal::{JOURNAL_FILE, Journal, LOCK_FILE, Progress};
use crate::step::Context;
use ornis_catalog::LogKey;
use ornis_clock::Clock;
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Level, Lock, Log, Version};
use ornis_durable::{read_document, replace_document};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, Outcome, Record, TargetMember};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often and for how long a refused task looks for the name of the one that holds the lock:
/// between taking the lock and writing its journal, a task has no name yet.
const NAME_PAUSE: Duration = Duration::from_millis(10);
const NAME_ATTEMPTS: usize = 200;

/// The engine of the tasks of one installation.
#[derive(Clone)]
pub struct Engine {
    /// The state folder.
    pub disk: Arc<dyn Disk>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// Where the identifiers of the tasks come from.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The log of `ornis`.
    pub log: Arc<dyn Log>,
    /// The record of `ornis`.
    pub record: Arc<Mutex<Record>>,
}

/// The name of a file of the state folder.
pub(crate) fn file(name: &str) -> Result<FileName, DiskError> {
    FileName::new(name).ok_or(DiskError::Refused)
}

impl Engine {
    /// Run `assistant` for `actor`: check every precondition, then do and verify each step. When
    /// it returns an error other than [`TaskError::Unsettled`], the installation is as before.
    pub fn run(&self, assistant: &Assistant, actor: Actor) -> Result<TaskIdentifier, TaskError> {
        let _lock = self.lock()?;
        self.settle_the_last()?;
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| TaskError::Randomness)?;
        let mut journal = Journal {
            version: Version,
            task,
            assistant: assistant.identifier.to_owned(),
            parameters: assistant.parameters.clone(),
            actor,
            action: assistant.action,
            target: assistant.target.clone(),
            expected_end: self.clock.now() + assistant.expected,
            interrupted: false,
            progress: Progress::Checking,
            on_disk: None,
        };
        self.write_journal(&mut journal)?;
        let unmet = self.unmet(assistant, task);
        if !unmet.is_empty() {
            self.remove(JOURNAL_FILE)?;
            return Err(TaskError::Refused(unmet));
        }
        self.go_on(assistant, &mut journal, 0)?;
        Ok(task)
    }

    /// The lock of the installation (ADM-7.1), or the task that holds it.
    pub(crate) fn lock(&self) -> Result<Lock, TaskError> {
        for _ in 0..NAME_ATTEMPTS {
            if let Some(lock) = self.disk.lock(&file(LOCK_FILE)?)? {
                return Ok(lock);
            }
            if let Ok(Some(journal)) = self.read_journal() {
                return Err(TaskError::Busy(Running {
                    assistant: journal.assistant,
                    expected_end: journal.expected_end,
                }));
            }
            std::thread::sleep(NAME_PAUSE);
        }
        Err(TaskError::Disk(DiskError::Refused))
    }

    /// End a task that is done or undone but not yet recorded. Any other journal waits for the
    /// next start, and no task runs before it.
    fn settle_the_last(&self) -> Result<(), TaskError> {
        match self.read_journal() {
            Ok(None) => Ok(self.remove(HOLD_FILE)?),
            Ok(Some(journal)) if matches!(journal.progress, Progress::Settling { .. }) => {
                self.settle(&journal).map_err(TaskError::Disk)
            }
            Ok(Some(journal)) => Err(TaskError::Unsettled {
                assistant: Some(journal.assistant),
            }),
            Err(DocumentError::Format) => Err(TaskError::Unsettled { assistant: None }),
            Err(DocumentError::Disk(error)) => Err(error.into()),
        }
    }

    /// Every precondition that is not met: the room first, then that of each step.
    fn unmet(&self, assistant: &Assistant, task: TaskIdentifier) -> Vec<Failure> {
        let mut unmet = Vec::new();
        for needed in &assistant.room {
            match needed.disk.room() {
                Ok(room) if room.free >= needed.bytes => {}
                Ok(room) => unmet.push(Failure::NoRoom {
                    code: needed.code,
                    needed: needed.bytes,
                    free: room.free,
                }),
                Err(error) => unmet.push(error.into()),
            }
        }
        let context = self.context(task);
        for step in &assistant.steps {
            context.log_step(Level::Info, step.identifier(), "check");
            unmet.extend(step.check(&context));
        }
        unmet
    }

    /// Do the steps from `first` on, then settle the task; undo it when one fails.
    pub(crate) fn go_on(&self, assistant: &Assistant, journal: &mut Journal, first: usize) -> Result<(), TaskError> {
        for position in first..assistant.steps.len() {
            if let Err(failure) = self.do_step(assistant, journal, position) {
                self.undo(assistant, journal, position)?;
                return Err(TaskError::Undone(failure));
            }
        }
        let outcome = if journal.interrupted {
            Outcome::Finished
        } else {
            Outcome::Done
        };
        journal.progress = Progress::Settling { outcome };
        if let Err(error) = self.write_journal(journal) {
            let last = assistant.steps.len().saturating_sub(1);
            self.undo(assistant, journal, last)?;
            return Err(TaskError::Undone(error.into()));
        }
        self.settle_or_leave(journal)
    }

    fn do_step(&self, assistant: &Assistant, journal: &mut Journal, position: usize) -> Result<(), Failure> {
        let context = self.context(journal.task);
        let step = &assistant.steps[position];
        journal.progress = Progress::Applying { step: position };
        self.write_journal(journal)?;
        if !step.services().is_empty() {
            // Written again at each such step: after an interruption it may be missing.
            self.write_hold(assistant, journal.task)?;
        }
        let applied = step.apply(&context);
        context.log_step(level_of(&applied), step.identifier(), "apply");
        applied?;
        let verified = step.verify(&context);
        context.log_step(level_of(&verified), step.identifier(), "verify");
        verified
    }

    /// Undo the steps from `last` back to the first, then settle the task.
    pub(crate) fn undo(&self, assistant: &Assistant, journal: &mut Journal, last: usize) -> Result<(), TaskError> {
        let context = self.context(journal.task);
        let unsettled = || TaskError::Unsettled {
            assistant: Some(assistant.identifier.to_owned()),
        };
        for position in (0..=last).rev() {
            let Some(step) = assistant.steps.get(position) else {
                continue;
            };
            journal.progress = Progress::Undoing { step: position };
            // A journal that cannot be written, on a full disk, does not stop the undoing: the
            // one before says the same, unless it says that an interruption is finished.
            let written = self.write_journal(journal).is_ok();
            if !written && journal.would_be_finished(assistant.finish_from) {
                return Err(unsettled());
            }
            let undone = step.undo(&context);
            context.log_step(level_of(&undone), step.identifier(), "undo");
            undone.map_err(|_| unsettled())?;
        }
        let outcome = Outcome::Undone;
        journal.progress = Progress::Settling { outcome };
        if self.write_journal(journal).is_ok() {
            return self.settle_or_leave(journal);
        }
        // Without room for the journal, the task ends by removing it, which needs none. The hold
        // goes last: one without a journal is removed at the next start.
        let _recorded = self.record(journal, outcome);
        let ended = self.remove(JOURNAL_FILE).and_then(|()| self.remove(HOLD_FILE));
        ended.map_err(|_| unsettled())
    }

    /// Settle the task. If its entry cannot be written now, the journal keeps it for the next
    /// task or the next start: what the task did stands. Services that could not be given back
    /// stay held, and the task is not settled.
    fn settle_or_leave(&self, journal: &Journal) -> Result<(), TaskError> {
        self.remove(HOLD_FILE).map_err(|_| TaskError::Unsettled {
            assistant: Some(journal.assistant.clone()),
        })?;
        let _left = self.settle(journal);
        Ok(())
    }

    /// Give the services back, record the task and remove its journal.
    pub(crate) fn settle(&self, journal: &Journal) -> Result<(), DiskError> {
        let Progress::Settling { outcome } = journal.progress else {
            return Ok(());
        };
        self.remove(HOLD_FILE)?;
        self.record(journal, outcome)?;
        self.remove(JOURNAL_FILE)?;
        let level = if outcome == Outcome::Undone {
            Level::Warn
        } else {
            Level::Info
        };
        let values = [("outcome", outcome.as_str().to_owned())];
        self.context(journal.task).log(level, LogKey::TASK_ENDED, &values);
        Ok(())
    }

    /// Record what the task changed, and that an interrupted one was settled (PRC-7.2). What the
    /// record already ends with is not written twice.
    fn record(&self, journal: &Journal, outcome: Outcome) -> Result<(), DiskError> {
        let mut record = self.record.lock().unwrap_or_else(PoisonError::into_inner);
        if record.ends_with(Action::TaskSettled, journal.task) {
            return Ok(());
        }
        let recorded = record.ends_with(journal.action, journal.task);
        let mut write = |action, actor| {
            let entry = NewEntry {
                actor,
                action,
                target: journal.target.clone().with(TargetMember::Outcome, outcome.as_str()),
                task: journal.task,
            };
            record.append(self.clock.as_ref(), entry).map_err(|error| error.0)
        };
        let changed = !journal.interrupted || outcome == Outcome::Finished;
        if changed && !recorded {
            write(journal.action, journal.actor.clone())?;
        }
        if journal.interrupted {
            write(Action::TaskSettled, Actor::ORNIS)?;
        }
        Ok(())
    }

    /// Hold every service that the task touches (PRC-7.3).
    pub(crate) fn write_hold(&self, assistant: &Assistant, task: TaskIdentifier) -> Result<(), DiskError> {
        let hold = Hold::new(task, assistant.services());
        replace_document(self.disk.as_ref(), &file(HOLD_FILE)?, &hold).map_err(disk_error)
    }

    pub(crate) fn remove(&self, name: &str) -> Result<(), DiskError> {
        self.disk.remove(&file(name)?)
    }

    pub(crate) fn context(&self, task: TaskIdentifier) -> Context<'_> {
        Context {
            task,
            clock: self.clock.as_ref(),
            log: self.log.as_ref(),
        }
    }

    pub(crate) fn read_journal(&self) -> Result<Option<Journal>, DocumentError> {
        read_document(self.disk.as_ref(), &file(JOURNAL_FILE)?)
    }

    pub(crate) fn write_journal(&self, journal: &mut Journal) -> Result<(), DiskError> {
        let written = replace_document(self.disk.as_ref(), &file(JOURNAL_FILE)?, journal).map_err(disk_error);
        // A full disk leaves the file as it was; after another failure it may be the new one.
        if written != Err(DiskError::Full) {
            journal.on_disk = Some(journal.progress);
        }
        written
    }
}

const fn level_of(result: &Result<(), Failure>) -> Level {
    if result.is_ok() { Level::Info } else { Level::Error }
}

/// The failure of the disk; a document of the engine always has a JSON form.
const fn disk_error(error: DocumentError) -> DiskError {
    match error {
        DocumentError::Disk(error) => error,
        DocumentError::Format => DiskError::Refused,
    }
}

//! What the engine keeps on the disk of a task: its journal, its hold and its entry in the record.

use crate::assistant::Assistant;
use crate::engine::Engine;
use crate::failure::TaskError;
use crate::hold::{HOLD_FILE, Hold};
use crate::journal::{JOURNAL_FILE, Journal, Progress, Task};
use ornis_durable::{DiskError, DocumentError, FileName, read_document, replace_document};
use ornis_record::{Action, Actor, NewEntry, Outcome};
use std::sync::PoisonError;

/// The name of a file of the state folder.
pub(crate) fn file(name: &str) -> Result<FileName, DiskError> {
    FileName::new(name).ok_or(DiskError::Refused)
}

/// The failure of the disk; a document of the engine always has a JSON form.
const fn disk_error(error: DocumentError) -> DiskError {
    match error {
        DocumentError::Disk(error) => error,
        DocumentError::Format => DiskError::Refused,
    }
}

/// Why the document `name` cannot be used.
fn unknown(name: &'static str) -> impl Fn(DocumentError) -> TaskError {
    move |error| match error {
        DocumentError::Disk(error) => error.into(),
        DocumentError::Format => TaskError::Unknown(name),
    }
}

impl Engine {
    pub(crate) fn read_journal(&self) -> Result<Option<Journal>, DocumentError> {
        read_document(self.disk.as_ref(), &file(JOURNAL_FILE)?)
    }

    /// The journal that is left, once it and the hold are known to be whole: a damaged one, or one
    /// of another version, is never replaced nor deleted (PRC-7.6).
    pub(crate) fn left_journal(&self) -> Result<Option<Journal>, TaskError> {
        read_document::<Hold>(self.disk.as_ref(), &file(HOLD_FILE)?).map_err(unknown(HOLD_FILE))?;
        self.read_journal().map_err(unknown(JOURNAL_FILE))
    }

    /// Write how far the task is, on the disk when it returns.
    pub(crate) fn write_journal(&self, task: &mut Task, progress: Progress) -> Result<(), DiskError> {
        task.journal.progress = progress;
        let written = self.put_journal(&task.journal);
        self.after_journal(task, written)
    }

    /// The same for a task that is being undone, which may use the reserve.
    pub(crate) fn write_journal_of_undo(&self, task: &mut Task, progress: Progress) -> Result<(), DiskError> {
        task.journal.progress = progress;
        let written = self.with_reserve(|| self.put_journal(&task.journal));
        self.after_journal(task, written)
    }

    fn put_journal(&self, journal: &Journal) -> Result<(), DiskError> {
        replace_document(self.disk.as_ref(), &file(JOURNAL_FILE)?, journal).map_err(disk_error)
    }

    /// Note what the disk may hold after a write of the journal (PRC-7.7).
    fn after_journal(&self, task: &mut Task, written: Result<(), DiskError>) -> Result<(), DiskError> {
        match written {
            Ok(()) => task.is_written(),
            Err(_) => task.is_not_written(&self.read_journal()),
        }
        written
    }

    /// Hold every service that the task touches (PRC-7.3), once in each run of the program: after
    /// an interruption the file may be missing.
    pub(crate) fn hold(&self, assistant: &Assistant, task: &mut Task) -> Result<(), DiskError> {
        if !task.held {
            let hold = Hold::new(task.journal.task, assistant.services());
            replace_document(self.disk.as_ref(), &file(HOLD_FILE)?, &hold).map_err(disk_error)?;
            task.held = true;
        }
        Ok(())
    }

    pub(crate) fn remove(&self, name: &str) -> Result<(), DiskError> {
        self.disk.remove(&file(name)?)
    }

    /// Record what the task changed, and that an interrupted one was settled (PRC-7.2), with the
    /// room of the reserve when there is no other. What the record already ends with is not
    /// written twice.
    pub(crate) fn record(&self, journal: &Journal, outcome: Outcome) -> Result<(), DiskError> {
        let mut record = self.record.lock().unwrap_or_else(PoisonError::into_inner);
        if record.ends_with(Action::TaskSettled, journal.task) {
            return Ok(());
        }
        let recorded = record.ends_with(journal.action, journal.task);
        let mut write = |action, actor| {
            let entry = NewEntry {
                actor,
                action,
                target: journal.target.clone().with_outcome(outcome),
                task: journal.task,
            };
            self.with_reserve(|| {
                let appended = record.append(self.clock.as_ref(), entry.clone());
                appended.map_err(|error| error.0)
            })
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
}

//! The task that waits for room (PRC-8.5): another program took that of the reserve. It ends as
//! soon as there is room, with no restart and before any other task.

use crate::assistant::Assistants;
use crate::engine::Engine;
use crate::failure::TaskError;
use crate::journal::{Journal, Progress, Task};
use crate::recovery::Settled;
use ornis_record::Outcome;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The task of an engine that waits for room, if there is one. Its copies are the same.
#[derive(Clone, Default)]
pub struct Waiting(Arc<Mutex<Option<Task>>>);

impl Waiting {
    fn task(&self) -> MutexGuard<'_, Option<Task>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn put(&self, task: &Task) {
        *self.task() = Some(task.clone());
    }

    fn take(&self) -> Option<Task> {
        self.task().take()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.task().is_none()
    }
}

impl Engine {
    /// Go on with the task that waits for room, if there is one: the program calls it again and
    /// again. `None` when no task waited, or it still waits for its entry.
    pub fn go_on_waiting(&self, assistants: &dyn Assistants) -> Result<Option<Settled>, TaskError> {
        if self.waiting.is_empty() {
            return Ok(None);
        }
        let _lock = self.lock()?;
        let Some(left) = self.left_journal()? else {
            // Another process ended it.
            self.waiting.take();
            return Ok(None);
        };
        let settled = self.resume(assistants, &left)?;
        Ok(settled.filter(|_| self.waiting.is_empty()))
    }

    /// Go on with the task that waits, from where this program left it: what it undid is not
    /// undone again, because its services may work since. `None` when none waits, or `left`, the
    /// journal of the disk, is not that of it.
    pub(crate) fn resume(&self, assistants: &dyn Assistants, left: &Journal) -> Result<Option<Settled>, TaskError> {
        let Some(mut task) = self.waiting.take().filter(|task| task.left(left)) else {
            return Ok(None);
        };
        let finished = matches!(task.journal.progress, Progress::Settling { outcome } if outcome != Outcome::Undone);
        if task.to_undo > 0 {
            let Some(assistant) = self.built(assistants, &task.journal) else {
                self.waiting.put(&task);
                return Err(task.unsettled());
            };
            self.undo_left(&assistant, &mut task)?;
        } else if finished {
            self.settle_or_leave(&task)?;
        } else {
            self.end_undone(&mut task)?;
        }
        Ok(Some(Settled {
            assistant: task.journal.assistant,
            task: task.journal.task,
            finished,
        }))
    }
}

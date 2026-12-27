//! The task that waits (PRC-8.5): another program took the room of the reserve, or the disk failed
//! otherwise. It ends as soon as the disk works, with no restart and before any other task.

use crate::assistant::Assistants;
use crate::engine::{Engine, not_begun};
use crate::failure::TaskError;
use crate::hold::HOLD_FILE;
use crate::journal::{Journal, Progress, Task};
use crate::keeping::file;
use crate::recovery::Settled;
use ornis_durable::DiskError;
use ornis_record::Outcome;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The task of an engine that waits, if there is one. Its copies are the same.
#[derive(Clone, Default)]
pub struct Waiting(Arc<Mutex<Option<Task>>>);

impl Waiting {
    fn task(&self) -> MutexGuard<'_, Option<Task>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn put(&self, task: &Task) {
        *self.task() = Some(task.clone());
    }

    /// The task has ended: only then it waits no longer, whatever fails before.
    pub(crate) fn clear(&self) {
        *self.task() = None;
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.task().is_none()
    }
}

impl Engine {
    /// Go on with the task that waits, if there is one, or remove what is left of one that ended:
    /// the program calls it again and again. `None` when no task waited, or it still waits for its
    /// entry.
    pub fn go_on_waiting(&self, assistants: &dyn Assistants) -> Result<Option<Settled>, TaskError> {
        if self.waiting.is_empty() && !self.is_left() {
            return Ok(None);
        }
        let _lock = self.lock()?;
        let settled = self.settle_the_last(assistants)?;
        Ok(settled.filter(|_| self.waiting.is_empty()))
    }

    /// Whether a hold without its journal is left, or the journal of a task that only has to end.
    fn is_left(&self) -> bool {
        match self.left_journal() {
            Ok(Some(journal)) => matches!(journal.progress, Progress::Checking | Progress::Settling { .. }),
            Ok(None) => file(HOLD_FILE)
                .and_then(|hold| self.disk.read(&hold))
                .is_ok_and(|hold| hold.is_some()),
            Err(_) => false,
        }
    }

    /// End a task that waits, that is done or undone but not yet recorded, or that began none of
    /// its steps, as a start does. Any other journal waits for the next start, and no task runs
    /// before it.
    pub(crate) fn settle_the_last(&self, assistants: &dyn Assistants) -> Result<Option<Settled>, TaskError> {
        let Some(journal) = self.left_journal()? else {
            self.remove(HOLD_FILE)?;
            self.waiting.clear();
            return Ok(None);
        };
        if let Some(settled) = self.resume(assistants, &journal)? {
            return Ok(Some(settled));
        }
        let (mut task, outcome) = match journal.progress {
            Progress::Settling { outcome } => (Task::on_disk(journal), outcome),
            Progress::Checking => (Task::found(journal), Outcome::Undone),
            Progress::Applying { .. } | Progress::Undoing { .. } => {
                return Err(TaskError::Unsettled {
                    assistant: journal.assistant,
                });
            }
        };
        let finished = self.end(&mut task, outcome)?;
        Ok(Some(task.settled(finished)))
    }

    /// Refuse a new task while another still waits.
    pub(crate) fn nothing_waits(&self) -> Result<(), TaskError> {
        let ended = self.waiting.is_empty();
        ended.then_some(()).ok_or(not_begun(DiskError::Full))
    }

    /// Go on with the task that waits, from where this program left it: what it undid is not
    /// undone again. It waits until it ends. `None` when none waits, or `left`, the journal of the
    /// disk, is not that of it.
    pub(crate) fn resume(&self, assistants: &dyn Assistants, left: &Journal) -> Result<Option<Settled>, TaskError> {
        let waiting = self.waiting.task().clone();
        let Some(mut task) = waiting.filter(|task| task.left(left)) else {
            self.waiting.clear();
            return Ok(None);
        };
        if let Progress::Applying { step } = &task.journal.progress {
            // One that can only be finished: a start would go on from the same step.
            let assistant = self.built(assistants, &task.journal);
            let known = assistant.and_then(|assistant| Some((assistant.position(step)?, assistant)));
            let (position, assistant) = known.ok_or_else(|| task.unsettled())?;
            let finished = self.finish_from(&assistant, &mut task, position)?;
            return Ok(Some(task.settled(finished)));
        }
        let finished = matches!(task.journal.progress, Progress::Settling { outcome } if outcome != Outcome::Undone);
        if task.to_undo > 0 {
            let assistant = self.built(assistants, &task.journal);
            let assistant = assistant.ok_or_else(|| task.unsettled())?;
            self.undo_left(&assistant, &mut task)?;
        } else if finished {
            self.settle_or_leave(&task)?;
        } else {
            self.end_undone(&mut task)?;
        }
        Ok(Some(task.settled(finished)))
    }
}

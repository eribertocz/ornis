//! What an interrupted task left: finished or undone at the next start (PRC-7.2).

use crate::assistant::Assistants;
use crate::engine::Engine;
use crate::failure::TaskError;
use crate::hold::HOLD_FILE;
use crate::journal::{Journal, Progress};
use ornis_durable::DocumentError;
use ornis_random::TaskIdentifier;
use ornis_record::Outcome;

/// An interrupted task that is settled now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    /// The identifier of its assistant.
    pub assistant: String,
    /// Its own identifier.
    pub task: TaskIdentifier,
    /// Whether it was finished (`task.finished`); otherwise it was undone (`task.undone`).
    pub finished: bool,
}

impl Engine {
    /// Finish or undo the task that a crash or a power cut interrupted, as its journal allows,
    /// and record it. `None` when no task was interrupted. It is called at every start, before
    /// any held service.
    pub fn recover(&self, assistants: &dyn Assistants) -> Result<Option<Settled>, TaskError> {
        let _lock = self.lock()?;
        let mut journal = match self.read_journal() {
            Ok(Some(journal)) => journal,
            Ok(None) => {
                self.remove(HOLD_FILE)?;
                return Ok(None);
            }
            Err(DocumentError::Format) => return Err(TaskError::Unsettled { assistant: None }),
            Err(DocumentError::Disk(error)) => return Err(error.into()),
        };
        journal.interrupted = true;
        journal.on_disk = Some(journal.progress);
        let finished = match journal.progress {
            Progress::Checking => self.end(&mut journal, Outcome::Undone)?,
            Progress::Settling { outcome } => {
                let undone = outcome == Outcome::Undone;
                let outcome = if undone { outcome } else { Outcome::Finished };
                self.end(&mut journal, outcome)?
            }
            Progress::Applying { step } => self.continue_from(assistants, &mut journal, step, true)?,
            Progress::Undoing { step } => self.continue_from(assistants, &mut journal, step, false)?,
        };
        Ok(Some(Settled {
            assistant: journal.assistant,
            task: journal.task,
            finished,
        }))
    }

    /// Settle a task that has nothing left to do or to undo; whether it is finished.
    fn end(&self, journal: &mut Journal, outcome: Outcome) -> Result<bool, TaskError> {
        journal.progress = Progress::Settling { outcome };
        self.settle(journal)?;
        Ok(outcome != Outcome::Undone)
    }

    /// Finish the task from `step` on when the journal and the assistant allow it, or undo it from
    /// `step` back; whether it is finished.
    fn continue_from(
        &self,
        assistants: &dyn Assistants,
        journal: &mut Journal,
        step: usize,
        forward: bool,
    ) -> Result<bool, TaskError> {
        let built = assistants.build(&journal.assistant, &journal.parameters);
        let Some(assistant) = built.filter(|assistant| step < assistant.steps.len()) else {
            return Err(TaskError::Unsettled {
                assistant: Some(journal.assistant.clone()),
            });
        };
        if forward && step >= assistant.finish_from {
            return match self.go_on(&assistant, journal, step) {
                Ok(()) => Ok(true),
                Err(TaskError::Undone(_)) => Ok(false),
                Err(error) => Err(error),
            };
        }
        self.undo(&assistant, journal, step)?;
        Ok(false)
    }
}

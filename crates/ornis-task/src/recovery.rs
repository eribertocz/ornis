//! What an interrupted task left: finished or undone at the next start (PRC-7.2).

use crate::assistant::{Assistant, Assistants};
use crate::engine::Engine;
use crate::failure::TaskError;
use crate::hold::HOLD_FILE;
use crate::journal::{Journal, Progress, Task};
use crate::step::Step;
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

impl Task {
    /// This task, settled now.
    pub(crate) fn settled(self, finished: bool) -> Settled {
        Settled {
            assistant: self.journal.assistant,
            task: self.journal.task,
            finished,
        }
    }
}

impl Engine {
    /// Finish or undo the task that a crash or a power cut interrupted, as its journal allows,
    /// and record it. `None` when no task was interrupted. It is called at every start, before
    /// any held service.
    pub fn recover(&self, assistants: &dyn Assistants) -> Result<Option<Settled>, TaskError> {
        let _lock = self.lock()?;
        let Some(journal) = self.left_journal()? else {
            self.remove(HOLD_FILE)?;
            self.waiting.clear();
            return Ok(None);
        };
        if let Some(settled) = self.resume(assistants, &journal)? {
            return Ok(Some(settled));
        }
        let progress = journal.progress.clone();
        let mut task = Task::found(journal);
        let finished = match progress {
            Progress::Checking => self.end(&mut task, Outcome::Undone)?,
            Progress::Settling { outcome } => {
                let undone = outcome == Outcome::Undone;
                let outcome = if undone { outcome } else { Outcome::Finished };
                self.end(&mut task, outcome)?
            }
            Progress::Applying { step } => self.continue_from(assistants, &mut task, &step, true)?,
            Progress::Undoing { step } => self.continue_from(assistants, &mut task, &step, false)?,
        };
        Ok(Some(task.settled(finished)))
    }

    /// The assistant of `journal`, only when this version has exactly the steps of the journal, in
    /// their order: with any other, what it would finish or undo is not the task (PRC-7.10).
    pub(crate) fn built(&self, assistants: &dyn Assistants, journal: &Journal) -> Option<Assistant> {
        let built = assistants.build(&journal.assistant, &journal.parameters)?;
        let same = built.repeated().is_none() && built.step_identifiers() == journal.steps;
        same.then_some(built)
    }

    /// Finish the task from `step` on when the journal and the assistant allow it, or undo it from
    /// `step` back; whether it is finished.
    fn continue_from(
        &self,
        assistants: &dyn Assistants,
        task: &mut Task,
        step: &str,
        forward: bool,
    ) -> Result<bool, TaskError> {
        let built = self.built(assistants, &task.journal);
        let known = built.and_then(|assistant| Some((assistant.position(step)?, assistant)));
        let Some((position, assistant)) = known else {
            return Err(task.unsettled());
        };
        let did_nothing =
            |step: &dyn Step| step.is_only_finished() && step.did_nothing(&self.context(task.journal.task));
        let is_as_before = || {
            assistant
                .steps
                .get(position)
                .is_some_and(|step| did_nothing(step.as_ref()))
        };
        if forward && assistant.finishes(step) && !is_as_before() {
            return self.finish_from(&assistant, task, position);
        }
        self.undo(&assistant, task, position + 1)?;
        Ok(false)
    }

    /// Go on with the task from the step at `position`; whether it is finished, and not undone.
    pub(crate) fn finish_from(
        &self,
        assistant: &Assistant,
        task: &mut Task,
        position: usize,
    ) -> Result<bool, TaskError> {
        match self.go_on(assistant, task, position) {
            Ok(()) => Ok(true),
            Err(TaskError::Undone(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }
}

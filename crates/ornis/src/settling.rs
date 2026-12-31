//! What a start does with the task that the last run left (PRC-7.2).

use crate::arguments::Folders;
use crate::output::Output;
use crate::own_assistants::OwnAssistants;
use crate::run::Parts;
use crate::state::StateError;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_findings::Code;
use ornis_notices::Board;
use ornis_task::{Engine, TaskError};

/// Finish or undo the task that the last run left, before any held service (PRC-7.2). One that
/// cannot be settled is told, and the program goes on with its services held.
pub(crate) fn settle(
    engine: &Engine,
    assistants: &OwnAssistants,
    (folders, parts): (&Folders, &Parts),
    output: &mut Output<'_>,
    board: &mut Board,
) -> Result<(), ErrorMessage> {
    match engine.recover(assistants) {
        Ok(settled) => {
            let settled = settled.iter();
            settled.for_each(|settled| assistants.tell_settled(settled, board, parts.clock.now()));
            Ok(())
        }
        Err(TaskError::Unsettled { assistant }) => {
            output.error(&ErrorMessage::new(ErrorKey::TASK_UNSETTLED, None).with("task", assistant));
            Ok(())
        }
        Err(TaskError::Unfinished { assistant }) => {
            output.error(&ErrorMessage::new(ErrorKey::TASK_UNFINISHED, None).with("task", assistant));
            Ok(())
        }
        Err(TaskError::Unknown(file)) => Err(StateError::Unknown(file).message(&folders.state)),
        Err(TaskError::Busy(running)) => Err(ErrorMessage::new(ErrorKey::BUSY, Some(Code::TaskRunning.as_str()))
            .with("task", running.assistant)
            .with("time", parts.zone.zone().written(running.expected_end))),
        Err(_) => Err(StateError::Unusable.message(&folders.state)),
    }
}

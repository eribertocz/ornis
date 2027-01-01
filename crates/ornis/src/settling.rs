//! What a start does with the task that the last run left (PRC-7.2).

use crate::arguments::Folders;
use crate::output::Output;
use crate::own_assistants::OwnAssistants;
use crate::run::Parts;
use crate::state::StateError;
use crate::waiting::until;
use ornis_catalog::{ErrorKey, ErrorMessage, LogKey};
use ornis_durable::{Disk, DiskError, FileName, Level};
use ornis_findings::Code;
use ornis_notices::Board;
use ornis_task::{Engine, JOURNAL_FILE, LOCK_FILE, TaskError};
use std::pin::Pin;
use std::time::Duration;

/// How long after a look at the lock that somebody holds without a journal comes the next one.
const AGAIN: Duration = Duration::from_millis(500);

/// Wait until nobody holds the lock without a journal: the console of the run before may still start a service, and gives the lock back
/// when that ends. The log says once that it waits. Whether it is so before `stop` ends.
pub(crate) async fn is_free(
    disk: &dyn Disk,
    output: &Output<'_>,
    mut stop: Pin<&mut impl Future<Output = ()>>,
) -> bool {
    // What cannot be known counts as a task.
    let has_a_task = || {
        let journal = FileName::new(JOURNAL_FILE).ok_or(DiskError::Refused);
        !matches!(journal.and_then(|journal| disk.reader(&journal)), Ok(None))
    };
    let is_held = || {
        let lock = FileName::new(LOCK_FILE).and_then(|file| disk.lock(&file).ok());
        // What fails, and a task with its journal, the settling tells.
        matches!(lock, Some(None)) && !has_a_task()
    };
    let mut is_told = false;
    while is_held() {
        if !std::mem::replace(&mut is_told, true) {
            output.log(Level::Info, LogKey::WAITING);
        }
        if until(stop.as_mut(), tokio::time::sleep(AGAIN)).await.is_none() {
            return false;
        }
    }
    true
}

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

//! The pause of Ornis (PRC-3.2): each order answers once the services stopped, or once they start again.

use super::backing::told;
use super::behind::Behind;
use crate::pause::Pauses;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_record::Actor;
use ornis_task::{Assistants, Engine, TaskError};
use std::sync::Arc;

impl Behind {
    /// Why a short task, whose order waits for its end, did not do it.
    pub(super) fn not_done(&self, error: &TaskError) -> Refusal {
        match error {
            TaskError::Busy(_) | TaskError::Held => self.busy(),
            TaskError::Refused(failures) => failures.first().map_or(Refusal::failed(), told),
            TaskError::Undone(failure) => told(failure),
            _ => Refusal::failed(),
        }
    }
}

type Act = fn(&Pauses, &Engine, &dyn Assistants, Actor) -> Result<bool, TaskError>;

fn act(behind: &Behind, call: &Call, act: Act) -> Result<Given, Refusal> {
    let pauses = behind.assistance.pauses.as_ref().ok_or(Refusal::failed())?;
    drop(behind.alone()?);
    let actor = Behind::actor(&call.person);
    let done = act(pauses, &behind.engine, behind.assistance.all.as_ref(), actor);
    // What the page shows next is how the services are now.
    behind.pieces.look();
    done.map_err(|error| behind.not_done(&error))?;
    Ok(Given::default())
}

/// `pauseOrnis`.
pub(super) fn pause(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    act(behind, call, Pauses::pause)
}

/// `resumeOrnis`.
pub(super) fn resume(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    act(behind, call, Pauses::resume)
}

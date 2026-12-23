//! `ornis run` (PRC-7.5): from the configuration to the stop signal.

use crate::arguments::Folders;
use crate::language;
use crate::output::Output;
use crate::state::{State, StateError};
use crate::watch::{Watch, WatchedFolder};
use ornis_catalog::{ErrorKey, ErrorMessage, LogKey};
use ornis_clock::{Clock, Monotonic, ZoneSource};
use ornis_configuration::{CONFIGURATION_FILE, Configuration};
use ornis_durable::{Level, SystemDisk};
use ornis_findings::Code;
use ornis_random::Randomness;
use ornis_schedule::ASK_AGAIN;
use ornis_task::{Assistant, Assistants, Engine, JOURNAL_FILE, Parameters, TaskError};
use std::sync::Arc;

/// The program stopped cleanly.
pub const STOPPED: u8 = 0;
/// The configuration or the start failed.
pub const FAILED: u8 = 1;
/// The arguments are wrong.
pub const WRONG_ARGUMENTS: u8 = 2;

/// What the program takes from the system.
pub struct Parts {
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The monotonic clock.
    pub monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// The time zone.
    pub zone: Arc<dyn ZoneSource + Send + Sync>,
    /// The source of randomness.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The folders whose disks are watched.
    pub watched: Vec<WatchedFolder>,
}

/// The assistants of this version: each comes with its own issue.
struct NoAssistants;

impl Assistants for NoAssistants {
    fn build(&self, _identifier: &str, _parameters: &Parameters) -> Option<Assistant> {
        None
    }
}

/// Start, go on until `stop` ends, and give the exit code.
pub async fn run(folders: &Folders, parts: &Parts, output: &mut Output<'_>, stop: impl Future<Output = ()>) -> u8 {
    let configuration = match Configuration::of_folder(&SystemDisk::new(&folders.configuration)) {
        Ok(configuration) => configuration,
        Err(error) => {
            let file = folders.configuration.join(CONFIGURATION_FILE);
            for message in error.messages(&file.display().to_string()) {
                output.error(&message);
            }
            return FAILED;
        }
    };
    output.language = configuration.language.unwrap_or_else(language::of_system);
    let state = State::open(Arc::new(SystemDisk::new(&folders.state)), parts.clock.as_ref());
    let state = state.map_err(|error| error.message(&folders.state));
    let state = state.and_then(|state| settle(&state, folders, parts, output).map(|()| state));
    let mut state = match state {
        Ok(state) => state,
        Err(message) => {
            output.error(&message);
            return FAILED;
        }
    };
    output.log(Level::Info, LogKey::STARTED);
    go_on(&mut state, parts, stop).await;
    output.log(Level::Info, LogKey::STOPPED);
    STOPPED
}

/// Finish or undo the task that the last run left, before any held service (PRC-7.2). One that
/// cannot be settled is told, and the program goes on with its services held.
fn settle(state: &State, folders: &Folders, parts: &Parts, output: &mut Output<'_>) -> Result<(), ErrorMessage> {
    let engine = Engine {
        disk: state.disk.clone(),
        clock: parts.clock.clone(),
        randomness: parts.randomness.clone(),
        log: output.log.clone(),
        record: state.record.clone(),
    };
    match engine.recover(&NoAssistants) {
        Ok(_) => Ok(()),
        Err(TaskError::Unsettled {
            assistant: Some(assistant),
        }) => {
            output.error(&ErrorMessage::new(ErrorKey::TASK_UNSETTLED, None).with("task", assistant));
            Ok(())
        }
        Err(TaskError::Unsettled { assistant: None }) => Err(StateError::Unknown(JOURNAL_FILE).message(&folders.state)),
        Err(TaskError::Busy(running)) => Err(ErrorMessage::new(ErrorKey::BUSY, Some(Code::TaskRunning.as_str()))
            .with("task", running.assistant)
            .with("time", parts.zone.zone().written(running.expected_end))),
        Err(_) => Err(StateError::Unusable.message(&folders.state)),
    }
}

/// Look every minute until `stop` ends.
async fn go_on(state: &mut State, parts: &Parts, stop: impl Future<Output = ()>) {
    let mut watch = Watch::new(parts.watched.clone(), state);
    let mut stop = std::pin::pin!(stop);
    loop {
        watch.look(state, parts.clock.as_ref(), parts.monotonic.as_ref());
        if tokio::time::timeout(ASK_AGAIN, stop.as_mut()).await.is_ok() {
            return;
        }
    }
}

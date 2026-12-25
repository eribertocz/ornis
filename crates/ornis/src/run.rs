//! `ornis run` (PRC-7.5): from the configuration to the stop signal.

use crate::arguments::Folders;
use crate::language;
use crate::memory_watch::MemoryWatch;
use crate::network::address::Address;
use crate::network::{Background, NetworkDoors, NetworkWatch};
use crate::office::{Office, is_unsettled};
use crate::output::Output;
use crate::service_watch::ServiceWatch;
use crate::state::{State, StateError};
use crate::watch::{Watch, WatchedFolder};
use ornis_catalog::{ErrorKey, ErrorMessage, LogKey};
use ornis_clock::{Clock, Monotonic, ZoneSource};
use ornis_configuration::{CONFIGURATION_FILE, Configuration};
use ornis_durable::{Disk, Level, SystemDisk};
use ornis_findings::Code;
use ornis_module::ServiceName;
use ornis_random::Randomness;
use ornis_schedule::ASK_AGAIN;
use ornis_task::{Assistant, Assistants, Engine, Parameters, TaskError, Waiting};
use std::sync::Arc;

/// The program stopped cleanly.
pub const STOPPED: u8 = 0;
/// The configuration or the start failed.
pub const FAILED: u8 = 1;
/// The arguments are wrong.
pub const WRONG_ARGUMENTS: u8 = 2;

/// What the program takes from the system.
pub struct Parts {
    /// The state folder.
    pub state: Arc<dyn Disk>,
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
    /// The office door, when this installation has it.
    pub office: Option<Office>,
    /// The doors of its network.
    pub network: Option<NetworkDoors>,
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
    let configuration = match Configuration::of_folder(&SystemDisk::of_a_person(&folders.configuration)) {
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
    let state = State::open(parts.state.clone(), parts.clock.as_ref());
    let state = state.map_err(|error| error.message(&folders.state));
    let started = state.and_then(|state| {
        let engine = engine(&state, parts, output);
        settle(&engine, folders, parts, output).map(|()| (state, engine))
    });
    let (mut state, engine) = match started {
        Ok(started) => started,
        Err(message) => {
            output.error(&message);
            return FAILED;
        }
    };
    output.log(Level::Info, LogKey::STARTED);
    tell_unsettled(parts, output);
    let network = network(&configuration, parts);
    go_on(&mut state, &engine, parts, network, output, stop).await;
    output.log(Level::Info, LogKey::STOPPED);
    STOPPED
}

/// The engine of the tasks of `state`.
fn engine(state: &State, parts: &Parts, output: &Output<'_>) -> Engine {
    Engine {
        disk: state.disk.clone(),
        clock: parts.clock.clone(),
        randomness: parts.randomness.clone(),
        log: output.log.clone(),
        record: state.record.clone(),
        waiting: Waiting::default(),
    }
}

/// Finish or undo the task that the last run left, before any held service (PRC-7.2). One that
/// cannot be settled is told, and the program goes on with its services held.
fn settle(engine: &Engine, folders: &Folders, parts: &Parts, output: &mut Output<'_>) -> Result<(), ErrorMessage> {
    match engine.recover(&NoAssistants) {
        Ok(_) => Ok(()),
        Err(TaskError::Unsettled { assistant }) => {
            output.error(&ErrorMessage::new(ErrorKey::TASK_UNSETTLED, None).with("task", assistant));
            Ok(())
        }
        Err(TaskError::Unknown(file)) => Err(StateError::Unknown(file).message(&folders.state)),
        Err(TaskError::Busy(running)) => Err(ErrorMessage::new(ErrorKey::BUSY, Some(Code::TaskRunning.as_str()))
            .with("task", running.assistant)
            .with("time", parts.zone.zone().written(running.expected_end))),
        Err(_) => Err(StateError::Unusable.message(&folders.state)),
    }
}

/// Tell that the updater could not settle its operation: no service of a module starts until it does
/// (PRC-5.5).
fn tell_unsettled(parts: &Parts, output: &mut Output<'_>) {
    if parts
        .office
        .as_ref()
        .is_some_and(|office| is_unsettled(office.layout()))
    {
        let task = ServiceName::updater().to_string();
        output.error(&ErrorMessage::new(ErrorKey::TASK_UNSETTLED, None).with("task", task));
    }
}

/// The watch of the address of `configuration`, when it has one of its own in the office door.
fn network(configuration: &Configuration, parts: &Parts) -> Option<Background> {
    let (address, office) = (Address::of(configuration)?, parts.office.clone()?);
    let (clock, monotonic) = (parts.clock.clone(), parts.monotonic.clone());
    let doors = parts.network.clone()?;
    let watch = NetworkWatch::new(address, office, doors, clock, monotonic, parts.randomness.clone());
    // Without a thread nothing of the network is watched; the services go on.
    watch.start().ok()
}

/// Look every minute until `stop` ends, and go on with the task that waits (PRC-8.5).
async fn go_on(
    state: &mut State,
    engine: &Engine,
    parts: &Parts,
    network: Option<Background>,
    output: &mut Output<'_>,
    stop: impl Future<Output = ()>,
) {
    let mut watch = Watch::new(parts.watched.clone(), state);
    let (mut services, mut memory) = (ServiceWatch::default(), MemoryWatch::default());
    let mut stop = std::pin::pin!(stop);
    loop {
        if let Some(office) = &parts.office {
            // Before the watch of the disks, which keeps the notices when they changed.
            let (clock, monotonic) = (parts.clock.as_ref(), parts.monotonic.as_ref());
            memory.look(&office.services, &mut state.board, clock, monotonic);
        }
        if let Some(network) = &network {
            network.apply(&mut state.board, parts.clock.now());
        }
        watch.look(state, parts.clock.as_ref(), parts.monotonic.as_ref());
        if let Some(office) = &parts.office {
            for down in services.look(&office.services, parts.clock.as_ref(), parts.monotonic.as_ref()) {
                let zone = parts.zone.zone();
                output.error_with(|catalog| down.message(catalog, &zone));
            }
        }
        // One that still waits, or that another task delays, is tried again at the next look.
        let _waits = engine.go_on_waiting(&NoAssistants);
        if tokio::time::timeout(ASK_AGAIN, stop.as_mut()).await.is_ok() {
            return;
        }
    }
}

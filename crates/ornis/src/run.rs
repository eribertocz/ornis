//! `ornis run` (PRC-7.5): from the configuration to the stop signal.

use crate::arguments::Folders;
use crate::backup::{BACKUPS_FILE, Backups, RunningBackups, backups_of};
use crate::domain::OwnDomain;
use crate::identity::{
    CompanyAdministrators, Following, IdentityError, LAST_ADMINISTRATOR_FILE, Opened, PeopleAssistants, Places,
};
use crate::language;
use crate::memory_watch::MemoryWatch;
use crate::network::{NetworkDoors, RunningNetwork};
use crate::office::{Office, is_unsettled};
use crate::output::Output;
use crate::rotation::{Rotations, rotations_of};
use crate::seals::{RunningSeals, seals_of};
use crate::service_watch::ServiceWatch;
use crate::state::{State, StateError};
use crate::watch::{Watch, WatchedFolder};
use ornis_catalog::{ErrorKey, ErrorMessage, LogKey};
use ornis_clock::{Clock, Monotonic, Zone, ZoneSource};
use ornis_configuration::{CONFIGURATION_FILE, Configuration, IdentityPath};
use ornis_durable::{Disk, DocumentError, Level, SystemDisk};
use ornis_findings::Code;
use ornis_local_call::Caller;
use ornis_module::ServiceName;
use ornis_notices::Board;
use ornis_random::Randomness;
use ornis_schedule::ASK_AGAIN;
use ornis_task::{Assistant, Assistants, Engine, Parameters, Settled, TaskError, Waiting};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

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
    /// The way to the backup helper.
    pub backup_helper: Option<Arc<dyn Caller>>,
}

/// The assistants of this version.
struct OwnAssistants {
    people: Option<PeopleAssistants>,
    domain: Option<OwnDomain>,
    backups: Option<Backups>,
    rotations: Option<Rotations>,
}

impl Assistants for OwnAssistants {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let of_domain = self
            .domain
            .as_ref()
            .and_then(|domain| domain.again(identifier, parameters));
        let of_backups = || self.backups.as_ref()?.build(identifier, parameters);
        let of_rotations = || self.rotations.as_ref()?.build(identifier, parameters);
        of_domain
            .or_else(of_backups)
            .or_else(of_rotations)
            .or_else(|| self.people.as_ref()?.build(identifier, parameters))
    }
}

impl OwnAssistants {
    /// Those of `configuration`, with the people as the disk has them.
    fn of(configuration: &Configuration, parts: &Parts, state: &State, people: &Opened) -> Result<Self, DocumentError> {
        let domain = OwnDomain::new(configuration, parts, state);
        let backups = backups_of(configuration, parts, state)?;
        let doors = (backups.as_ref(), domain.as_ref());
        Ok(Self {
            rotations: rotations_of(configuration, parts, doors, people.provider_keys()),
            people: people.assistants(),
            domain,
            backups,
        })
    }

    /// Go on with the task that waits. One that still waits, or that another task delays, is tried again at the next look.
    fn go_on(&self, engine: &Engine, board: &mut Board, now: SystemTime) {
        if let (Ok(Some(_)), Some(rotations)) = (engine.go_on_waiting(self), &self.rotations) {
            rotations.look().into_iter().for_each(|change| change.apply(board, now));
        }
    }

    /// Forget a new recovery key that nobody has seen since this program started, unless a task still puts it in force, and
    /// show whether the sheet of a new check code is missing.
    fn look_at_keys(&self, engine: &Engine, board: &mut Board, now: SystemTime) {
        let Some(rotations) = &self.rotations else { return };
        if !engine.has_a_task() {
            rotations.forget_new_recovery_key();
        }
        rotations.look().into_iter().for_each(|change| change.apply(board, now));
    }

    /// What the task `settled`, which the last run left, says in the notices.
    fn tell_settled(&self, settled: &Settled, board: &mut Board, now: SystemTime) {
        let of_backups = self.backups.iter().flat_map(|backups| backups.told_of_settled(settled));
        of_backups.for_each(|change| change.apply(board, now));
    }
}

/// How far behind a clock is wrong (PRC-4.4).
const LATE: Duration = Duration::from_secs(300);

/// The error of the state folder that `error` is.
const fn told(error: IdentityError) -> StateError {
    match error {
        IdentityError::Unusable => StateError::Unusable,
        IdentityError::Unknown(file) => StateError::Unknown(file),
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
    let started = state.and_then(|mut state| {
        let engine = engine(&state, parts, output);
        let unknown = |error| told(error).message(&folders.state);
        let people = Opened::open(places(&configuration, parts, &state)).map_err(unknown)?;
        let assistants = OwnAssistants::of(&configuration, parts, &state, &people);
        let assistants = assistants.map_err(|error| of_backups(error).message(&folders.state))?;
        settle(&engine, &assistants, (folders, parts), output, &mut state.board)?;
        assistants.look_at_keys(&engine, &mut state.board, parts.clock.now());
        let following = people.start(&engine).map_err(unknown)?;
        let of_company = company(&configuration, &state).map_err(unknown)?;
        let backups = follow_backups(&assistants, &configuration, parts, (&engine, &mut state));
        let people = People {
            assistants,
            following,
            of_company,
            backups,
            seals: seals_of(&configuration, parts, &state),
        };
        Ok((state, engine, people))
    });
    let (mut state, engine, mut people) = match started {
        Ok(started) => started,
        Err(message) => {
            output.error(&message);
            return FAILED;
        }
    };
    output.log(Level::Info, LogKey::STARTED);
    tell_unsettled(parts, output);
    let network = RunningNetwork::start(&configuration, parts, people.assistants.domain.as_ref());
    go_on(&mut state, &engine, parts, (network, &mut people), output, stop).await;
    output.log(Level::Info, LogKey::STOPPED);
    STOPPED
}

/// The people while the program runs.
struct People {
    assistants: OwnAssistants,
    following: Option<Following>,
    of_company: Option<CompanyAdministrators>,
    /// The backups, which are followed beside them.
    backups: Option<RunningBackups>,
    /// The outside copy of the record.
    seals: Option<RunningSeals>,
}

impl People {
    /// Follow the outside copy, and look whether an administrator of the company still signs in (ACS-5.3).
    fn look_beside(&mut self, state: &mut State, now: SystemTime, zone: &Zone) {
        if let Some(seals) = &mut self.seals {
            seals.follow(state, now, zone);
        }
        if let Some(change) = self.of_company.as_ref().and_then(|company| company.look(now)) {
            change.apply(&mut state.board, now);
        }
    }
}

/// The backups, followed from now on at the hour and in the folder of `configuration`.
fn follow_backups(
    assistants: &OwnAssistants,
    configuration: &Configuration,
    parts: &Parts,
    (engine, state): (&Engine, &mut State),
) -> Option<RunningBackups> {
    let backups = assistants.backups.clone()?;
    let chosen = (configuration.quiet_hour, configuration.backup.folder.clone());
    RunningBackups::start(backups, engine.clone(), chosen, state, &parts.zone.zone()).ok()
}

/// The error of the state folder when what is known of the backups cannot be read.
const fn of_backups(error: DocumentError) -> StateError {
    match error {
        DocumentError::Disk(_) => StateError::Unusable,
        DocumentError::Format => StateError::Unknown(BACKUPS_FILE),
    }
}

/// The administrators of a company, when the persons are those of its provider (IDP-1.1).
fn company(configuration: &Configuration, state: &State) -> Result<Option<CompanyAdministrators>, IdentityError> {
    if configuration.identity.path == IdentityPath::Bundled {
        return Ok(None);
    }
    let opened = CompanyAdministrators::open(state.disk.clone());
    opened.map(Some).map_err(|error| match error {
        DocumentError::Disk(_) => IdentityError::Unusable,
        DocumentError::Format => IdentityError::Unknown(LAST_ADMINISTRATOR_FILE),
    })
}

/// Where the people of this installation are, when it has the office door.
fn places(configuration: &Configuration, parts: &Parts, state: &State) -> Option<Places> {
    Some(Places {
        configuration: configuration.clone(),
        office: parts.office.clone()?,
        issuing: parts.network.as_ref()?.issuing.clone(),
        clock: parts.clock.clone(),
        monotonic: parts.monotonic.clone(),
        randomness: parts.randomness.clone(),
        state: state.disk.clone(),
    })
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
fn settle(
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

/// Look every minute until `stop` ends, and go on with the task that waits (PRC-8.5).
async fn go_on(
    state: &mut State,
    engine: &Engine,
    parts: &Parts,
    (network, people): (Option<RunningNetwork>, &mut People),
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
            network.follow(state, parts.clock.now(), &parts.zone.zone());
        }
        if let Some(following) = &people.following {
            let now = parts.clock.now();
            following
                .changes()
                .for_each(|change| change.apply(&mut state.board, now));
            if let Some(catalog) = output.catalogs.of(output.language) {
                following.tell(&mut state.board, &state.record, now, (catalog, &parts.zone.zone()));
            }
            let known = following.people.people().answered().max(state.memory.trusted());
            services.clock_is_behind(known.is_some_and(|known| now + LATE < known));
        }
        if let Some(backups) = &people.backups {
            backups.follow(state, parts.clock.now(), &parts.zone.zone());
        }
        people.look_beside(state, parts.clock.now(), &parts.zone.zone());
        watch.look(state, parts.clock.as_ref(), parts.monotonic.as_ref());
        if let Some(office) = &parts.office {
            for down in services.look(&office.services, parts.clock.as_ref(), parts.monotonic.as_ref()) {
                let zone = parts.zone.zone();
                output.error_with(|catalog| down.message(catalog, &zone));
            }
        }
        people.assistants.go_on(engine, &mut state.board, parts.clock.now());
        if tokio::time::timeout(ASK_AGAIN, stop.as_mut()).await.is_ok() {
            return;
        }
    }
}

//! `ornis run` (PRC-7.5): from the configuration to the stop signal.

use crate::arguments::Folders;
use crate::backup::{BACKUPS_FILE, RunningBackups};
use crate::console::{ConsolePart, Started as OfConsole};
use crate::identity::{CompanyAdministrators, Following, IdentityError, LAST_ADMINISTRATOR_FILE, Opened, Places};
use crate::language;
use crate::memory_watch::MemoryWatch;
use crate::network::{NetworkDoors, RunningNetwork};
use crate::office::{Office, is_unsettled};
use crate::opening;
use crate::output::Output;
use crate::own_assistants::OwnAssistants;
use crate::restore::{Desk, Driven, Order, drive, restores_of};
use crate::seals::{RunningSeals, SealWishes, seals_of};
use crate::service_watch::ServiceWatch;
use crate::state::{State, StateError};
use crate::waiting::{Next, follow_console};
use crate::watch::{Watch, WatchedFolder};
use ornis_catalog::{ErrorKey, ErrorMessage, Language, LogKey};
use ornis_clock::{Clock, Monotonic, Zone, ZoneSource};
use ornis_configuration::{CONFIGURATION_FILE, Configuration, IdentityPath};
use ornis_durable::{Disk, DocumentError, Level, SystemDisk};
use ornis_findings::Code;
use ornis_local_call::Caller;
use ornis_module::ServiceName;
use ornis_notices::Board;
use ornis_random::Randomness;
use ornis_task::{Engine, TaskError, Waiting};
use std::pin::Pin;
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
    /// Where a person asks for a restore.
    pub restores: Desk,
    /// Where a person asks to open the installation to other devices.
    pub openings: opening::Desk,
    /// The console, which lasts from the start of the program to its end.
    pub console: ConsolePart,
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

/// Do what comes between two starts, while nothing of before stays in the memory: the restore that `order` asks for, or that a cut
/// left (BKP-5.7), and then the opening to other devices (NET-1.6).
async fn between_starts(
    (folders, parts, output): (&Folders, &Parts, &Output<'_>),
    order: Option<Order>,
    mut stop: Pin<&mut impl Future<Output = ()>>,
) -> Result<Driven, StateError> {
    match drive((folders, parts, output.log.clone()), order, stop.as_mut()).await? {
        Driven::Ended => opening::drive((folders, parts, output.log.clone()), stop).await,
        Driven::Stopped => Ok(Driven::Stopped),
    }
}

/// Start, go on until `stop` ends, and give the exit code. What a person asked for that nothing may follow comes between two
/// starts.
pub async fn run(folders: &Folders, parts: &Parts, output: &mut Output<'_>, stop: impl Future<Output = ()>) -> u8 {
    let mut stop = std::pin::pin!(stop);
    let mut order = None;
    loop {
        match between_starts((folders, parts, output), order.take(), stop.as_mut()).await {
            Ok(Driven::Ended) => {}
            Ok(Driven::Stopped) => return STOPPED,
            Err(error) => {
                output.error(&error.message(&folders.state));
                return FAILED;
            }
        }
        match run_once(folders, parts, output, stop.as_mut()).await {
            Ended::Asked(asked) => order = asked.map(|asked| *asked),
            Ended::With(code) => return code,
        }
    }
}

/// How one run of the program ended.
enum Ended {
    /// With this exit code.
    With(u8),
    /// A restore, or without one an opening, was asked for, and nothing follows the installation any more.
    Asked(Option<Box<Order>>),
}

/// What one run of the program has, once it started.
type Started = (State, Engine, People);

/// Read everything that `folders` have, settle what the last run left, and follow the installation from now on.
fn begin(
    (folders, configuration): (&Folders, &Configuration),
    parts: &Parts,
    output: &mut Output<'_>,
) -> Result<Started, ErrorMessage> {
    let state = State::open(parts.state.clone(), parts.clock.as_ref());
    let mut state = state.map_err(|error| error.message(&folders.state))?;
    let engine = engine(&state, parts, output);
    let unknown = |error| told(error).message(&folders.state);
    let people = Opened::open(places(configuration, parts, &state)).map_err(unknown)?;
    let assistants = OwnAssistants::of(configuration, parts, &state, &people);
    let assistants = assistants.map_err(|error| of_backups(error).message(&folders.state))?;
    settle(&engine, &assistants, (folders, parts), output, &mut state.board)?;
    assistants.look_at_keys(&engine, &mut state.board, parts.clock.now());
    let following = people.start(&engine).map_err(unknown)?;
    let of_company = company(configuration, &state).map_err(unknown)?;
    let backups = follow_backups(&assistants, configuration, parts, (&engine, &mut state));
    let people = People {
        assistants,
        following,
        of_company,
        backups,
        seals: seals_of(configuration, parts, &state),
    };
    Ok((state, engine, people))
}

/// Start, and go on until `stop` ends or something is asked for that nothing may follow.
async fn run_once(
    folders: &Folders,
    parts: &Parts,
    output: &mut Output<'_>,
    stop: Pin<&mut impl Future<Output = ()>>,
) -> Ended {
    let configuration = match Configuration::of_folder(&SystemDisk::of_a_person(&folders.configuration)) {
        Ok(configuration) => configuration,
        Err(error) => {
            let file = folders.configuration.join(CONFIGURATION_FILE);
            for message in error.messages(&file.display().to_string()) {
                output.error(&message);
            }
            return Ended::With(FAILED);
        }
    };
    output.language = configuration.language.unwrap_or_else(language::of_system);
    let (mut state, engine, mut people) = match begin((folders, &configuration), parts, output) {
        Ok(started) => started,
        Err(message) => {
            output.error(&message);
            return Ended::With(FAILED);
        }
    };
    output.log(Level::Info, LogKey::STARTED);
    tell_unsettled(parts, output);
    let network = RunningNetwork::start(&configuration, parts, people.assistants.domain.as_ref());
    parts.restores.put(restores_of(folders, parts, &engine).ok().flatten());
    let openings = opening::openings_of(folders, parts, &engine).ok().flatten();
    parts.openings.put(openings);
    parts.console.desk.begin(&mut state, parts.clock.now());
    // Without its address or its provider there is nobody to sign in: the first start comes before it.
    let _is_open = people
        .of_console((&engine, folders), output.language)
        .open(&configuration, parts);
    let running = (network.as_ref(), &mut people);
    let next = go_on(&mut state, &engine, parts, running, output, stop).await;
    output.log(Level::Info, LogKey::STOPPED);
    parts.console.leave(next != Next::Stop);
    // What the console told until now, which nobody would hear later.
    parts.console.desk.follow(&mut state, parts.clock.now());
    if next == Next::Stop {
        return Ended::With(STOPPED);
    }
    let order = parts.restores.take_order();
    people.end();
    network.into_iter().for_each(RunningNetwork::end);
    Ended::Asked(order.map(Box::new))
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
    /// What the console reaches of them.
    fn of_console<'a>(&'a self, (engine, folders): (&'a Engine, &Folders), language: Language) -> OfConsole<'a> {
        let seals = self.seals.as_ref().map(|seals| SealWishes {
            configuration: Arc::new(SystemDisk::of_a_person(&folders.configuration)),
            record: engine.record.clone(),
            randomness: engine.randomness.clone(),
            clock: engine.clock.clone(),
            unwanted: seals.unwanted(),
        });
        OfConsole {
            engine,
            following: self.following.as_ref(),
            of_company: self.of_company.as_ref(),
            backups: self.assistants.backups.as_ref().zip(self.backups.as_ref()),
            language,
            seals,
        }
    }

    /// End everything that follows the installation, and wait for it: what it has in its memory is of before the restore.
    fn end(self) {
        self.following.into_iter().for_each(Following::end);
        self.backups.into_iter().for_each(RunningBackups::end);
    }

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

/// Look every minute until `stop` ends or something is asked for, and go on with the task that waits (PRC-8.5).
async fn go_on(
    state: &mut State,
    engine: &Engine,
    parts: &Parts,
    (network, people): (Option<&RunningNetwork>, &mut People),
    output: &mut Output<'_>,
    mut stop: Pin<&mut impl Future<Output = ()>>,
) -> Next {
    let mut watch = Watch::new(parts.watched.clone(), state);
    let (mut services, mut memory) = (ServiceWatch::default(), MemoryWatch::default());
    loop {
        if let Some(office) = &parts.office {
            // Before the watch of the disks, which keeps the notices when they changed.
            let (clock, monotonic) = (parts.clock.as_ref(), parts.monotonic.as_ref());
            memory.look(&office.services, &mut state.board, clock, monotonic);
        }
        if let Some(network) = network {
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
        if let Some(next) = follow_console(state, parts, stop.as_mut()).await {
            return next;
        }
    }
}

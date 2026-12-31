//! The program `ornis` (PRC-7.5): its arguments, then `run` or `--version`.
#![forbid(unsafe_code)]

use ornis::arguments::{Command, Folders, USAGE, parse};
use ornis::console::{ConsolePart, ProgramProbe};
use ornis::language;
use ornis::network::NetworkDoors;
#[cfg(any(target_os = "linux", windows))]
use ornis::new_recovery_key::{Ended, Person, allow, question};
use ornis::office::Office;
use ornis::output::Output;
use ornis::run::{FAILED, Parts, STOPPED, WRONG_ARGUMENTS, run};
#[cfg(any(target_os = "linux", windows))]
use ornis::service_watch::Services;
use ornis::stop::StopSignal;
use ornis::watch::WatchedFolder;
use ornis_catalog::Catalogs;
#[cfg(any(target_os = "linux", windows))]
use ornis_certificates::SystemRoots;
use ornis_clock::{SystemClock, SystemMonotonic, SystemZone};
use ornis_console::Files;
use ornis_durable::{Disk, StreamLog, SystemDisk, SystemRoom};
#[cfg(any(target_os = "linux", windows))]
use ornis_local_call::CallError;
use ornis_local_call::Caller;
#[cfg(target_os = "linux")]
use ornis_module::ServiceName;
#[cfg(any(target_os = "linux", windows))]
use ornis_module::{Layout, Owner};
#[cfg(target_os = "linux")]
use ornis_names::Service;
#[cfg(any(target_os = "linux", windows))]
use ornis_names::{InstallationName, Publisher, ResponderQuestion, SystemInterfaces, SystemResponders};
use ornis_random::SystemRandomness;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

/// The state folder and that of the programs (PRC-8.2).
fn watched(folders: &Folders) -> Vec<WatchedFolder> {
    let programs = std::env::current_exe().ok();
    let programs = programs.as_deref().and_then(Path::parent).map(Path::to_owned);
    let watch = |folder: PathBuf| WatchedFolder {
        folder: folder.display().to_string(),
        disk: Arc::new(SystemRoom::new(folder)),
    };
    [Some(folders.state.clone()), programs]
        .into_iter()
        .flatten()
        .map(watch)
        .collect()
}

/// The state folder. On Windows the services may read the hold and the pause in it, which they check before they start
/// (PRC-5.9, 6).
fn state_folder(folder: &Path) -> Arc<dyn Disk> {
    let disk = SystemDisk::new(folder);
    #[cfg(windows)]
    let disk = ornis_services::ReadableDisk::new(disk, &[ornis_task::HOLD_FILE, ornis::pause::PAUSE_FILE]);
    Arc::new(disk)
}

/// What publishes the names of an installation on this computer.
#[cfg(any(target_os = "linux", windows))]
fn publisher(installation: &InstallationName) -> Publisher {
    Publisher::new(installation, Box::new(SystemResponders), Box::new(ResponderQuestion))
}

/// The doors of the network of this computer.
#[cfg(target_os = "linux")]
fn network_here() -> NetworkDoors {
    let own = Service::ALL.map(|service| match service.owner() {
        "ornis" => "ornis".to_owned(),
        owner => format!("ornis-{owner}"),
    });
    // The page of a pause has the port of Ceyx (NET-4.7).
    let own = own.into_iter().chain([ServiceName::pause_page().to_string()]);
    NetworkDoors {
        issuing: Arc::new(IssuingHelper),
        interfaces: Arc::new(SystemInterfaces),
        publisher: Arc::new(publisher),
        has_own_responder: Arc::new(SystemResponders::needs_own),
        ports: Arc::new(ornis_ports::LinuxPorts::new(own.collect())),
        root: NetworkDoors::ROOT,
        trusted: Arc::new(SystemRoots),
    }
}

/// The doors of the network of this computer.
#[cfg(windows)]
fn network_here() -> NetworkDoors {
    let programs = ornis_windows::programs_folder().unwrap_or_default();
    NetworkDoors {
        issuing: Arc::new(IssuingHelper),
        interfaces: Arc::new(SystemInterfaces),
        publisher: Arc::new(publisher),
        has_own_responder: Arc::new(SystemResponders::needs_own),
        ports: Arc::new(ornis_ports::WindowsPorts::new(programs)),
        root: NetworkDoors::ROOT,
        trusted: Arc::new(SystemRoots),
    }
}

/// The way to the issuing helper, whose account is asked at each call: it exists once it is installed.
#[cfg(any(target_os = "linux", windows))]
struct IssuingHelper;

#[cfg(target_os = "linux")]
impl Caller for IssuingHelper {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let layout = Layout::linux(Path::new("/"));
        let account = ornis_services::account(Owner::IssuingHelper.service().to_string().as_str());
        let account = account.map_err(|_| CallError::Absent)?;
        ornis_local_call::SocketCaller::new(layout.issuing_call(true), account.0).call(message)
    }
}

#[cfg(windows)]
impl Caller for IssuingHelper {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let (programs, data) = (ornis_windows::programs_folder(), ornis_windows::data_folder());
        let (Ok(programs), Ok(data)) = (programs, data) else {
            return Err(CallError::Absent);
        };
        let layout = Layout::windows(&programs, &data);
        let account = ornis_windows::sid_of_account(&format!(r"NT SERVICE\{}", Owner::IssuingHelper.service()));
        let account = account.map_err(|_| CallError::Absent)?;
        ornis_local_call::PipeCaller::new(layout.issuing_call(true).display().to_string(), account).call(message)
    }
}

/// The way to the backup helper, which runs as the system.
#[cfg(target_os = "linux")]
fn backup_helper(layout: &Layout) -> Arc<dyn Caller> {
    Arc::new(ornis_local_call::SocketCaller::new(layout.backup_call(), 0))
}

/// The way to the backup helper, which runs as the system.
#[cfg(windows)]
fn backup_helper(layout: &Layout) -> Arc<dyn Caller> {
    let name = layout.backup_call().display().to_string();
    Arc::new(ornis_local_call::PipeCaller::new(name, SYSTEM))
}

/// The account of the system, with which the updater and the backup helper run.
#[cfg(windows)]
const SYSTEM: &str = "S-1-5-18";

/// The office door, when `folders` are those of this computer (PRC-5.9). An `ornis` that a person runs
/// on other folders has none.
#[cfg(target_os = "linux")]
fn office_here(folders: &Folders) -> Option<Office> {
    let layout = Layout::linux(Path::new("/"));
    if folders.state != layout.state(Owner::Ornis) {
        return None;
    }
    // The updater runs as the system.
    let updater = ornis_local_call::SocketCaller::new(layout.call(), 0);
    let manager = Arc::new(ornis_services::Systemd::new(layout.clone()));
    let services = Services { layout, manager };
    Some(Office {
        services,
        updater: Arc::new(updater),
    })
}

/// The office door, when `folders` are those of this computer (PRC-5.9). An `ornis` that a person runs
/// on other folders has none.
#[cfg(windows)]
fn office_here(folders: &Folders) -> Option<Office> {
    let layout = Layout::windows(
        &ornis_windows::programs_folder().ok()?,
        &ornis_windows::data_folder().ok()?,
    );
    if folders.state != layout.state(Owner::Ornis) {
        return None;
    }
    let updater = ornis_local_call::PipeCaller::new(layout.call().display().to_string(), SYSTEM);
    let manager = Arc::new(ornis_services::WindowsServices::new(layout.clone()));
    let services = Services { layout, manager };
    Some(Office {
        services,
        updater: Arc::new(updater),
    })
}

/// This system has no office door (INS-1.7).
#[cfg(not(any(target_os = "linux", windows)))]
fn office_here(_folders: &Folders) -> Option<Office> {
    None
}

/// The doors of the network, with the office door alone (INS-1.7).
fn network_with(office: Option<&Office>) -> Option<NetworkDoors> {
    #[cfg(any(target_os = "linux", windows))]
    return office.map(|_| network_here());
    #[cfg(not(any(target_os = "linux", windows)))]
    office.and(None)
}

/// The way to the backup helper, with the office door alone (INS-1.7).
fn backup_helper_with(office: Option<&Office>) -> Option<Arc<dyn Caller>> {
    #[cfg(any(target_os = "linux", windows))]
    return office.map(|office| backup_helper(office.layout()));
    #[cfg(not(any(target_os = "linux", windows)))]
    office.and(None)
}

/// The way to the call of the backup helper that is only of an administrator.
#[cfg(target_os = "linux")]
fn administrator_here() -> Option<(Layout, Arc<dyn Caller>)> {
    let layout = Layout::linux(Path::new("/"));
    let caller = ornis_local_call::SocketCaller::new(layout.backup_administrator_call(), 0);
    Some((layout, Arc::new(caller)))
}

/// The way to the call of the backup helper that is only of an administrator.
#[cfg(windows)]
fn administrator_here() -> Option<(Layout, Arc<dyn Caller>)> {
    let layout = Layout::windows(
        &ornis_windows::programs_folder().ok()?,
        &ornis_windows::data_folder().ok()?,
    );
    let name = layout.backup_administrator_call().display().to_string();
    Some((layout, Arc::new(ornis_local_call::PipeCaller::new(name, SYSTEM))))
}

/// `allow-new-recovery-key` on Windows, where this program starts itself again as an administrator: from the box "Run" it is not
/// one yet (BKP-2.11). Its window is of this program alone, and stays until the person closes it.
#[cfg(windows)]
fn allow_new_recovery_key() -> u8 {
    if ornis_windows::is_elevated_administrator() {
        return with_person(|person| {
            let code = allow_as_administrator(person);
            person.close();
            code
        });
    }
    let program = std::env::current_exe();
    let ended = program.and_then(|program| ornis_windows::run_as_administrator(&program, "allow-new-recovery-key"));
    match ended {
        Ok(code) => u8::try_from(code).unwrap_or(FAILED),
        Err(_) => with_person(|person| {
            person.tell(ornis_catalog::Key::RECOVERY_KEY_REFUSED);
            person.close();
            FAILED
        }),
    }
}

/// `allow-new-recovery-key` as whoever runs it: the backup helper answers only to root.
#[cfg(target_os = "linux")]
fn allow_new_recovery_key() -> u8 {
    with_person(allow_as_administrator)
}

/// Do `act` with the person at this computer, in the language of the system; [`FAILED`] without its texts.
#[cfg(any(target_os = "linux", windows))]
fn with_person(act: impl FnOnce(&mut Person<'_>) -> u8) -> u8 {
    let catalogs = Catalogs::read().ok();
    let catalog = catalogs
        .as_ref()
        .and_then(|catalogs| catalogs.of(language::of_system()));
    catalog.map_or(FAILED, |catalog| {
        act(&mut Person {
            catalog,
            input: &mut std::io::stdin().lock(),
            output: &mut std::io::stdout(),
        })
    })
}

/// Ask the person, and then the backup helper.
#[cfg(any(target_os = "linux", windows))]
fn allow_as_administrator(person: &mut Person<'_>) -> u8 {
    let Some((layout, helper)) = administrator_here() else {
        person.tell(ornis_catalog::Key::RECOVERY_KEY_FAILED);
        return FAILED;
    };
    let asked = question(&layout.configuration_file(Owner::Ornis));
    match allow(person, asked, helper.as_ref(), &SystemRandomness) {
        Ended::Allowed => STOPPED,
        Ended::Declined | Ended::Refused | Ended::Failed => FAILED,
    }
}

/// This system has no backup helper (INS-1.7).
#[cfg(not(any(target_os = "linux", windows)))]
fn allow_new_recovery_key() -> u8 {
    FAILED
}

/// The console of this program: its pages are inside it, and it listens on this computer.
fn console_here() -> ConsolePart {
    let listen = |at: std::net::SocketAddr| std::net::TcpListener::bind(at);
    ConsolePart::new(Files::built(), Arc::new(listen), Arc::new(ProgramProbe))
}

/// `run` on this system; [`FAILED`] when its parts cannot be made.
fn run_here(folders: &Folders) -> u8 {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let (Ok(runtime), Ok(catalogs)) = (runtime, Catalogs::read()) else {
        return FAILED;
    };
    let clock = Arc::new(SystemClock);
    let office = office_here(folders);
    let parts = Parts {
        state: state_folder(&folders.state),
        clock: clock.clone(),
        monotonic: Arc::new(SystemMonotonic::new()),
        zone: Arc::new(SystemZone),
        randomness: Arc::new(SystemRandomness),
        watched: watched(folders),
        network: network_with(office.as_ref()),
        backup_helper: backup_helper_with(office.as_ref()),
        restores: ornis::restore::Desk::default(),
        openings: ornis::opening::Desk::default(),
        console: console_here(),
        office,
    };
    let mut errors = std::io::stderr();
    let terminal = errors.is_terminal();
    let mut output = Output {
        catalogs,
        language: language::of_system(),
        log: Arc::new(StreamLog::new(std::io::stdout())),
        clock,
        terminal: terminal.then_some(&mut errors as &mut dyn Write),
    };
    runtime.block_on(async {
        let Ok(mut stop) = StopSignal::listen() else {
            return FAILED;
        };
        run(folders, &parts, &mut output, stop.received()).await
    })
}

fn main() -> ExitCode {
    let code = match parse(std::env::args_os().skip(1)) {
        Some(Command::Run(folders)) => run_here(&folders),
        Some(Command::AllowNewRecoveryKey) => allow_new_recovery_key(),
        Some(Command::Version) => {
            let written = writeln!(std::io::stdout(), "ornis {}", env!("CARGO_PKG_VERSION"));
            if written.is_ok() { STOPPED } else { FAILED }
        }
        None => {
            let _written = std::io::stderr().write_all(USAGE.as_bytes());
            WRONG_ARGUMENTS
        }
    };
    ExitCode::from(code)
}

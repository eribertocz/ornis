//! The program `ornis` (PRC-7.5): its arguments, then `run` or `--version`.
#![forbid(unsafe_code)]

use ornis::arguments::{Command, Folders, USAGE, parse};
use ornis::language;
use ornis::network::NetworkDoors;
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
use ornis_durable::{Disk, StreamLog, SystemDisk, SystemRoom};
#[cfg(any(target_os = "linux", windows))]
use ornis_local_call::CallError;
use ornis_local_call::Caller;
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

/// The state folder. On Windows the services may read the hold in it, which they check before they start
/// (PRC-5.9, 6).
fn state_folder(folder: &Path) -> Arc<dyn Disk> {
    let disk = SystemDisk::new(folder);
    #[cfg(windows)]
    let disk = ornis_services::ReadableDisk::new(disk, ornis_task::HOLD_FILE);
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
    NetworkDoors {
        issuing: Arc::new(IssuingHelper),
        interfaces: Arc::new(SystemInterfaces),
        publisher: Arc::new(publisher),
        has_own_responder: Arc::new(SystemResponders::needs_own),
        ports: Arc::new(ornis_ports::LinuxPorts::new(own.to_vec())),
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

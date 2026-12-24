//! The program `ornis` (PRC-7.5): its arguments, then `run` or `--version`.
#![forbid(unsafe_code)]

use ornis::arguments::{Command, Folders, USAGE, parse};
use ornis::language;
use ornis::office::Office;
use ornis::output::Output;
use ornis::run::{FAILED, Parts, STOPPED, WRONG_ARGUMENTS, run};
#[cfg(any(target_os = "linux", windows))]
use ornis::service_watch::Services;
use ornis::stop::StopSignal;
use ornis::watch::WatchedFolder;
use ornis_catalog::Catalogs;
use ornis_clock::{SystemClock, SystemMonotonic, SystemZone};
use ornis_durable::{Disk, StreamLog, SystemDisk, SystemRoom};
#[cfg(any(target_os = "linux", windows))]
use ornis_module::{Layout, Owner};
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
    /// The account of the system, with which the updater runs.
    const SYSTEM: &str = "S-1-5-18";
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

/// `run` on this system; [`FAILED`] when its parts cannot be made.
fn run_here(folders: &Folders) -> u8 {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let (Ok(runtime), Ok(catalogs)) = (runtime, Catalogs::read()) else {
        return FAILED;
    };
    let clock = Arc::new(SystemClock);
    let parts = Parts {
        state: state_folder(&folders.state),
        clock: clock.clone(),
        monotonic: Arc::new(SystemMonotonic::new()),
        zone: Arc::new(SystemZone),
        randomness: Arc::new(SystemRandomness),
        watched: watched(folders),
        office: office_here(folders),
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

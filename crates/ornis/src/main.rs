//! The program `ornis` (PRC-7.5): its arguments, then `run` or `--version`.
#![forbid(unsafe_code)]

use ornis::arguments::{Command, Folders, USAGE, parse};
use ornis::language;
use ornis::output::Output;
use ornis::run::{FAILED, Parts, STOPPED, WRONG_ARGUMENTS, run};
use ornis::stop::StopSignal;
use ornis::watch::WatchedFolder;
use ornis_catalog::Catalogs;
use ornis_clock::{SystemClock, SystemMonotonic, SystemZone};
use ornis_durable::{StreamLog, SystemDisk, SystemRoom};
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

/// `run` on this system; [`FAILED`] when its parts cannot be made.
fn run_here(folders: &Folders) -> u8 {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let (Ok(runtime), Ok(catalogs)) = (runtime, Catalogs::read()) else {
        return FAILED;
    };
    let clock = Arc::new(SystemClock);
    let parts = Parts {
        state: Arc::new(SystemDisk::new(&folders.state)),
        clock: clock.clone(),
        monotonic: Arc::new(SystemMonotonic::new()),
        zone: Arc::new(SystemZone),
        randomness: Arc::new(SystemRandomness),
        watched: watched(folders),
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

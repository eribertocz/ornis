//! The program `ornis-service-host`: its arguments, then the service.
#![forbid(unsafe_code)]

use ornis_service_host::arguments::{Command, parse, read};
use ornis_service_host::starting::may_start_now;
use std::process::ExitCode;

/// The service may not start: systemd leaves the unit stopped, without a failure.
const HELD: u8 = 1;
/// The arguments, or the file that they name, are wrong.
const WRONG: u8 = 255;

/// The runtime of this process, on the systems where a signal is an event of it. The threads that wait for the output are never waited for at the end.
#[cfg(unix)]
fn block_on<T>(work: impl Future<Output = T>) -> Option<T> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    let done = runtime.block_on(work);
    runtime.shutdown_background();
    Some(done)
}

fn main() -> ExitCode {
    let Some(command) = parse(std::env::args_os().skip(1)) else {
        return ExitCode::from(WRONG);
    };
    let (Command::Run(file) | Command::MayStart(file) | Command::Ready(file)) = &command;
    let Ok(service) = read(file) else {
        return ExitCode::from(WRONG);
    };
    let code = match command {
        Command::MayStart(_) if may_start_now(&service, ornis_services::updater_has_settled()) => 0,
        Command::MayStart(_) => {
            // To the journal of the system: with its rights nothing is written in the logs of a module.
            let line = ornis_service_host::kept::held_line(&ornis_clock::SystemClock, service.service.as_str());
            let _nobody_reads = std::io::Write::write_all(&mut std::io::stdout(), &line);
            HELD
        }
        #[cfg(unix)]
        Command::Ready(_) => {
            let main = std::env::var("MAINPID").ok();
            let runs = || ornis_service_host::run::is_running(main.as_deref());
            let longest = ornis_service_host::ready::LONGEST_WAIT;
            let started = ornis_service_host::ready::until_started(&service, main.as_deref(), runs, longest);
            u8::from(block_on(started) != Some(true))
        }
        #[cfg(unix)]
        Command::Run(_) => {
            use ornis_clock::SystemClock;
            use ornis_service_host::kept::{LogFolder, ServiceLog};
            let disk = Box::new(LogFolder::new(&service.logs));
            let name = service.service.as_str();
            let log = ServiceLog::start(disk, Box::new(SystemClock), name, service.log_bytes);
            block_on(ornis_service_host::run::run(&service, log)).unwrap_or(WRONG)
        }
        #[cfg(windows)]
        Command::Run(_) => {
            let ran = ornis_windows::run_service(service.service.as_str(), ornis_service_host::run_windows::run);
            if ran.is_ok() { 0 } else { WRONG }
        }
        // Only systemd asks: on Windows the service itself says that it has started.
        #[cfg(windows)]
        Command::Ready(_) => WRONG,
    };
    ExitCode::from(code)
}

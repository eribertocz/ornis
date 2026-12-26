//! The program `ornis-issuing-helper`: `serve`, which only the service manager runs, with its own account.
#![forbid(unsafe_code)]

use std::process::ExitCode;

/// The arguments are wrong, or this system has no office door.
const WRONG: u8 = 2;

#[cfg(any(target_os = "linux", windows))]
fn serve() -> u8 {
    use ornis_clock::SystemClock;
    use ornis_durable::{StreamLog, SystemDisk};
    use ornis_issuing_helper::{Domain, Helper, Kept, SignedDns, serve_here};
    use ornis_module::{Layout, Owner};
    use ornis_random::SystemRandomness;
    use std::sync::Arc;
    #[cfg(target_os = "linux")]
    let layout = Layout::linux(std::path::Path::new("/"));
    #[cfg(windows)]
    let layout = match (ornis_windows::programs_folder(), ornis_windows::data_folder()) {
        (Ok(programs), Ok(data)) => Layout::windows(&programs, &data),
        _ => return WRONG,
    };
    let disk = SystemDisk::new(layout.secrets(Owner::IssuingHelper));
    let log = StreamLog::new(std::io::stdout());
    let (kept, clock, randomness) = (
        Kept::new(Arc::new(disk)),
        Arc::new(SystemClock),
        Arc::new(SystemRandomness),
    );
    let dns = SignedDns::new(clock.clone(), randomness.clone());
    let domain = Domain::new(kept.clone(), Arc::new(dns), randomness, clock.clone());
    let helper = Helper::new(kept, domain, clock, Arc::new(log));
    // It only ends when it could not begin: the service manager tries again.
    u8::from(!serve_here(helper, &layout))
}

#[cfg(not(any(target_os = "linux", windows)))]
fn serve() -> u8 {
    WRONG
}

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let code = match arguments.as_slice() {
        [command] if command == "serve" => serve(),
        _ => WRONG,
    };
    ExitCode::from(code)
}

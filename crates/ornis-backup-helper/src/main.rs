//! The program `ornis-backup-helper`: `serve`, which only the service manager runs, with the rights of the system.
#![forbid(unsafe_code)]

use std::process::ExitCode;

/// The arguments are wrong, or this system has no office door.
const WRONG: u8 = 2;

#[cfg(any(target_os = "linux", windows))]
mod here {
    use ornis_backup_helper::{
        Authority, BEFORE_FOLDER, BeforeFolder, Helper, Kept, Parts, Refusal, SystemPlaces, record_key,
    };
    use ornis_clock::SystemClock;
    use ornis_durable::{Log, SystemDisk};
    use ornis_local_call::{CallError, Caller};
    use ornis_module::{Layout, Owner};
    use ornis_random::{SystemRandomness, TaskIdentifier};
    use ornis_release_files::Platform;
    use ornis_services::DiskRows;
    use std::sync::Arc;

    /// The platform of the computer where this program runs; `None` for one that has no office door.
    fn platform() -> Option<Platform> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => Some(Platform::LinuxX64),
            ("linux", "aarch64") => Some(Platform::LinuxArm64),
            ("windows", "x86_64") => Some(Platform::WindowsX64),
            _ => None,
        }
    }

    /// Ask the issuing helper at the call of the system, as the updater does: the answer is not that of `ornis`.
    fn call(layout: &Layout, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let (address, service) = (layout.issuing_call(false), Owner::IssuingHelper.service());
        #[cfg(target_os = "linux")]
        {
            let account = ornis_services::account(service.as_str()).map_err(|_| CallError::Absent)?;
            ornis_local_call::SocketCaller::new(address, account.0).call(message)
        }
        #[cfg(windows)]
        {
            let account = ornis_windows::sid_of_account(&format!(r"NT SERVICE\{service}"));
            let account = account.map_err(|_| CallError::Absent)?;
            ornis_local_call::PipeCaller::new(address.display().to_string(), account).call(message)
        }
    }

    /// Ask the updater to record the signing key of `fingerprint`: it takes that from the system alone.
    fn record(layout: &Layout, fingerprint: &str) -> bool {
        #[cfg(target_os = "linux")]
        let updater = ornis_local_call::SocketCaller::new(layout.call(), 0);
        #[cfg(windows)]
        let updater = ornis_local_call::PipeCaller::new(layout.call().display().to_string(), "S-1-5-18");
        let task = TaskIdentifier::draw(&SystemRandomness);
        task.is_ok_and(|task| record_key(&updater, task, fingerprint))
    }

    /// The authority of this installation.
    fn authority(layout: &Layout) -> Result<Option<Authority>, Refusal> {
        let task = TaskIdentifier::draw(&SystemRandomness).map_err(|_| Refusal::Authority)?;
        let answer = call(layout, &Authority::question(task)).map_err(|_| Refusal::Authority)?;
        Authority::read(&answer)
    }

    /// The helper of this computer, which writes its lines to `log`.
    pub fn helper(layout: &Layout, log: Arc<dyn Log>) -> Option<Helper> {
        #[cfg(target_os = "linux")]
        let places = SystemPlaces::new(Arc::new(ornis_services::LinuxGround), |name| {
            ornis_services::account(name).ok()
        });
        #[cfg(windows)]
        let places = SystemPlaces::new(Arc::new(ornis_services::WindowsGround));
        let (of_authority, of_keys, own) = (layout.clone(), layout.clone(), layout.secrets(Owner::BackupHelper));
        Some(Helper::new(Parts {
            updater: ornis_updater_files::Kept::new(Arc::new(SystemDisk::new(layout.updater()))),
            rows: Arc::new(DiskRows::new(layout.clone())),
            places: Arc::new(places),
            kept: Kept::new(
                Arc::new(SystemDisk::new(&own)),
                BeforeFolder::System(own.join(BEFORE_FOLDER)),
            ),
            authority: Box::new(move || authority(&of_authority)),
            record_key: Box::new(move |code| record(&of_keys, code)),
            platform: platform()?,
            clock: Arc::new(SystemClock),
            randomness: Arc::new(SystemRandomness),
            log,
            layout: layout.clone(),
        }))
    }
}

#[cfg(target_os = "linux")]
fn serve() -> u8 {
    let log = ornis_durable::StreamLog::new(std::io::stdout());
    let Ok(layout) = ornis_services::layout_here() else {
        return WRONG;
    };
    let Some(helper) = here::helper(&layout, std::sync::Arc::new(log)) else {
        return WRONG;
    };
    // It only ends when it could not begin: the service manager tries again.
    u8::from(!ornis_backup_helper::serve_here(&helper, &layout))
}

#[cfg(windows)]
fn serve() -> u8 {
    u8::from(ornis_windows::run_service("ornis-backup-helper", run).is_err())
}

/// What the service does while the manager runs it: its exit code.
#[cfg(windows)]
fn run(running: &ornis_windows::Running) -> u32 {
    ornis_services::layout_here().map_or(WRONG.into(), |layout| {
        ornis_backup_helper::serve_here(running, &layout, here::helper)
    })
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

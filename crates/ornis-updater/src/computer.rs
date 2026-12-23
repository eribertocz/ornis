//! The parts of this computer.

use crate::kept::Kept;
use crate::network::NoNetwork;
use crate::updater::Updater;
use ornis_clock::SystemClock;
use ornis_durable::{Log, SystemDisk};
use ornis_module::Layout;
use ornis_random::SystemRandomness;
use ornis_release_files::Platform;
use ornis_services::DiskRows;
use ornis_sigstore::{Program, Request, Sha256, SignerPolicy, Verdict, Verifier};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The SHA-256 of the `ornis-sigstore` built with this program (TEC-5.4).
const BUILT_SIGSTORE_SHA256: Option<&str> = option_env!("ORNIS_SIGSTORE_SHA256");

/// The platform of this program, or `None` when it has no office door (INS-1.7).
pub fn platform_here() -> Option<Platform> {
    let name = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x86-64",
        ("linux", "aarch64") => "linux-arm64",
        ("windows", "x86_64") => "windows-x86-64",
        _ => return None,
    };
    Platform::parse(name)
}

/// The folders of this computer.
pub fn layout_here() -> std::io::Result<Layout> {
    #[cfg(windows)]
    return Ok(Layout::windows(
        &ornis_windows::programs_folder()?,
        &ornis_windows::data_folder()?,
    ));
    #[cfg(unix)]
    Ok(Layout::linux(Path::new("/")))
}

/// The bytes of memory of this computer; 0 when they are not known, so that each service has twice what
/// it needs (PRC-6.1).
fn memory_here() -> u64 {
    #[cfg(windows)]
    return ornis_windows::computer_memory().unwrap_or(0);
    #[cfg(unix)]
    {
        let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let line = text.lines().find_map(|line| line.strip_prefix("MemTotal:"));
        let kibibytes = line.and_then(|line| line.split_whitespace().next()?.parse::<u64>().ok());
        kibibytes.map_or(0, |kibibytes| kibibytes.saturating_mul(1024))
    }
}

/// The updater of this computer, which writes its lines in `log`; `None` on a system without the office
/// door.
#[cfg(any(target_os = "linux", windows))]
pub fn updater_here(layout: Layout, log: Arc<dyn Log>) -> Option<Updater> {
    #[cfg(target_os = "linux")]
    let (manager, ground) = (
        ornis_services::Systemd::new(layout.clone()),
        ornis_services::LinuxGround,
    );
    #[cfg(windows)]
    let (manager, ground) = (
        ornis_services::WindowsServices::new(layout.clone()),
        ornis_services::WindowsGround,
    );
    #[cfg(windows)]
    let disk = ornis_services::ReadableDisk::new(SystemDisk::new(layout.updater()), crate::kept::PERMISSION_FILE);
    #[cfg(target_os = "linux")]
    let disk = SystemDisk::new(layout.updater());
    Some(Updater {
        kept: Kept::new(Arc::new(disk)),
        manager: Arc::new(manager),
        ground: Arc::new(ground),
        rows: Arc::new(DiskRows::new(layout.clone())),
        network: Arc::new(NoNetwork),
        randomness: Arc::new(SystemRandomness),
        clock: Arc::new(SystemClock),
        log,
        computer_bytes: memory_here(),
        layout,
    })
}

/// The updater of this computer: this system has no office door (INS-1.7).
#[cfg(not(any(target_os = "linux", windows)))]
pub fn updater_here(_layout: Layout, _log: Arc<dyn Log>) -> Option<Updater> {
    None
}

/// Verifies nothing: the program was built without the digest of its verifier.
struct Unavailable;

impl Verifier for Unavailable {
    fn verify(&self, _: &Request, _: &SignerPolicy) -> Verdict {
        Verdict::Incomplete
    }
}

/// The verifier and the trust material beside this program (TEC-5.4, DLV-14.10).
pub fn verifier_here() -> (Box<dyn Verifier>, PathBuf) {
    let program = std::env::current_exe().ok();
    let folder = program
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(Path::new(""))
        .to_owned();
    let name = format!("ornis-sigstore{}", std::env::consts::EXE_SUFFIX);
    let trust = folder.join("trust");
    match BUILT_SIGSTORE_SHA256.and_then(Sha256::from_hex) {
        Some(expected) => (Box::new(Program::new(folder.join(name), expected)), trust),
        None => (Box::new(Unavailable), trust),
    }
}

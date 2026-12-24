//! The updater of this computer, on the systems with the office door (INS-1.7).

use crate::kept::Kept;
use crate::network::NoNetwork;
use crate::updater::Updater;
use ornis_clock::SystemClock;
use ornis_durable::{Log, SystemDisk};
use ornis_module::Layout;
use ornis_random::SystemRandomness;
use ornis_services::DiskRows;
use std::sync::Arc;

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

/// The updater of this computer, which writes its lines in `log`.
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

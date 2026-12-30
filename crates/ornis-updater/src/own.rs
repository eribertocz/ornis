//! The updater of this computer, on the systems with the office door (INS-1.7).

use crate::leaf::HelperIssuer;
use crate::network::NetworkDoors;
use crate::updater::Updater;
use ornis_certificates::StoredRoots;
use ornis_clock::SystemClock;
use ornis_durable::{Log, SystemDisk};
use ornis_module::Layout;
#[cfg(target_os = "linux")]
use ornis_module::ServiceName;
use ornis_random::SystemRandomness;
use ornis_services::{DiskRows, ThisComputer, memory_here};
use ornis_updater_files::Kept;
use std::sync::Arc;

/// The doors of the network of this computer.
#[cfg(target_os = "linux")]
fn network_here(_layout: &Layout) -> NetworkDoors {
    // The services whose ports are those of the installation.
    let own = ornis_names::Service::ALL.map(|service| match service.owner() {
        "ornis" => "ornis".to_owned(),
        owner => format!("ornis-{owner}"),
    });
    // The page of a pause has the port of Ceyx (NET-4.7).
    let own = own.into_iter().chain([ServiceName::pause_page().to_string()]);
    NetworkDoors {
        firewall: Arc::new(ornis_firewall::LinuxFirewall::default()),
        trust: Arc::new(ornis_trust::LinuxTrust),
        hosts: Arc::new(ornis_names::SystemHosts::new("/etc/hosts")),
        ports: Arc::new(ornis_ports::LinuxPorts::new(own.collect())),
    }
}

/// The doors of the network of this computer.
#[cfg(windows)]
fn network_here(layout: &Layout) -> NetworkDoors {
    let windows = ornis_windows::windows_folder().unwrap_or_else(|_| r"C:\Windows".into());
    NetworkDoors {
        firewall: Arc::new(ornis_firewall::WindowsFirewall::default()),
        trust: Arc::new(ornis_trust::WindowsTrust),
        hosts: Arc::new(ornis_names::SystemHosts::new(
            windows.join(r"System32\drivers\etc\hosts"),
        )),
        ports: Arc::new(ornis_ports::WindowsPorts::new(layout.programs().to_owned())),
    }
}

/// The way to the issuing helper, whose account is asked at each call: it exists only once it is installed.
struct IssuingHelper(std::path::PathBuf);

impl ornis_local_call::Caller for IssuingHelper {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, ornis_local_call::CallError> {
        use ornis_local_call::CallError;
        #[cfg(target_os = "linux")]
        {
            let account = ornis_services::account("ornis-issuing-helper").map_err(|_| CallError::Absent)?;
            ornis_local_call::SocketCaller::new(&self.0, account.0).call(message)
        }
        #[cfg(windows)]
        {
            let account = ornis_windows::sid_of_account(r"NT SERVICE\ornis-issuing-helper");
            let account = account.map_err(|_| CallError::Absent)?;
            ornis_local_call::PipeCaller::new(self.0.display().to_string(), account).call(message)
        }
    }
}

fn issuing_helper(layout: &Layout) -> Arc<dyn ornis_local_call::Caller> {
    Arc::new(IssuingHelper(layout.issuing_call(false).to_owned()))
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
    let disk = ornis_services::ReadableDisk::new(
        SystemDisk::new(layout.updater()),
        &[ornis_updater_files::PERMISSION_FILE],
    );
    #[cfg(target_os = "linux")]
    let disk = SystemDisk::new(layout.updater());
    Some(Updater {
        kept: Kept::new(Arc::new(disk)),
        manager: Arc::new(manager),
        ground: Arc::new(ground),
        rows: Arc::new(DiskRows::new(layout.clone())),
        network: network_here(&layout),
        computer: Arc::new(ThisComputer::new(layout.clone())),
        issuer: Arc::new(HelperIssuer::new(issuing_helper(&layout))),
        roots: Arc::new(StoredRoots),
        randomness: Arc::new(SystemRandomness),
        clock: Arc::new(SystemClock),
        log,
        computer_bytes: memory_here(),
        layout,
    })
}

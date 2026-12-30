//! The checks of phase 2 once the address is prepared (INS-5.2): each says what is wrong, never changes it, and
//! what cannot be read is no failure.

use crate::network::address::Address;
use ornis_firewall::{NetworkCategory, system_network_category};
use ornis_names::{Interfaces, Service, SystemInterfaces, own_address};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What the checks read of a computer.
pub trait Computer: Send + Sync {
    /// The address that this computer finds for `host`.
    fn resolved(&self, host: &str) -> Option<IpAddr>;

    /// Whether `address` is of this computer.
    fn is_here(&self, address: IpAddr) -> bool;

    /// The category of the network that reaches the other devices, on Windows.
    fn category(&self) -> Option<NetworkCategory>;

    /// Whether two folders are on different disks: one disk that fails takes both when they are not.
    fn are_apart(&self, one: &Path, other: &Path) -> Option<bool>;

    /// Whether the disk of `folder` is encrypted.
    fn is_encrypted(&self, folder: &Path) -> Option<bool>;

    /// Whether the computer sleeps while it is plugged in.
    fn sleeps(&self) -> Option<bool>;
}

/// What was found of an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The names that do not give this computer (`ORN_INS_NAME_UNRESOLVED`).
    pub unresolved: Vec<String>,
    /// Whether Windows holds the network for public, so that no other device arrives
    /// (`ORN_INS_NETWORK_PUBLIC`).
    pub is_public: bool,
    /// Whether rules that a person wrote in the firewall refuse the other devices, where somebody can say it.
    pub is_refused: Option<bool>,
    /// Whether the disk of the system is encrypted: a recommendation (INS-5.3).
    pub is_encrypted: Option<bool>,
    /// Whether the computer sleeps while it is plugged in: a recommendation.
    pub sleeps: Option<bool>,
}

impl Found {
    /// Whether nothing stops the first start: a recommendation never does (INS-5.3).
    pub const fn is_good(&self) -> bool {
        self.unresolved.is_empty() && !self.is_public && !matches!(self.is_refused, Some(true))
    }
}

/// Look at `computer`, whose address is `address` and whose disk of the system holds `system`;
/// `is_refused` is what the updater said of its firewall when it prepared the address.
pub fn look(computer: &dyn Computer, address: &Address, system: &Path, is_refused: Option<bool>) -> Found {
    // The names of a domain lead to this computer from every device, and the others are in its own file (NET-2.10).
    let is_right = |found: IpAddr| found == Ipv4Addr::LOCALHOST || (address.has_domain && computer.is_here(found));
    let names = Service::ALL.map(|service| address.host_of(service));
    let others = address.is_for_others;
    Found {
        unresolved: names
            .into_iter()
            .filter(|name| !computer.resolved(name).is_some_and(is_right))
            .collect(),
        is_public: others && computer.category() == Some(NetworkCategory::Public),
        is_refused: is_refused.filter(|_| others),
        is_encrypted: computer.is_encrypted(system),
        sleeps: others.then(|| computer.sleeps()).flatten(),
    }
}

/// This computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThisComputer;

impl Computer for ThisComputer {
    fn resolved(&self, host: &str) -> Option<IpAddr> {
        ornis_names::resolved(host)
    }

    fn is_here(&self, address: IpAddr) -> bool {
        let found = SystemInterfaces.list().unwrap_or_default();
        found.iter().any(|interface| interface.addresses.contains(&address))
    }

    fn category(&self) -> Option<NetworkCategory> {
        let own = own_address(&SystemInterfaces.list().ok()?)?;
        system_network_category(own.address.into())
    }

    fn are_apart(&self, one: &Path, other: &Path) -> Option<bool> {
        #[cfg(target_os = "linux")]
        return crate::network::linux_disks::are_apart(one, other);
        #[cfg(windows)]
        {
            // A folder of another computer has no disk here.
            let is_remote = |path: &Path| path.to_string_lossy().starts_with(r"\\") && !path.starts_with(r"\\?\");
            if is_remote(one) != is_remote(other) {
                return Some(true);
            }
            let (one, other) = (ornis_windows::disks_of(one).ok()?, ornis_windows::disks_of(other).ok()?);
            Some(one.is_disjoint(&other))
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            let _unused = (one, other);
            None
        }
    }

    fn is_encrypted(&self, folder: &Path) -> Option<bool> {
        #[cfg(target_os = "linux")]
        return crate::network::linux_disks::is_encrypted(folder);
        #[cfg(windows)]
        return bitlocker(folder);
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            let _unused = folder;
            None
        }
    }

    fn sleeps(&self) -> Option<bool> {
        #[cfg(target_os = "linux")]
        return crate::network::linux_disks::sleeps(Path::new("/"));
        #[cfg(windows)]
        return ornis_windows::sleeps_plugged_in();
        #[cfg(not(any(target_os = "linux", windows)))]
        None
    }
}

/// Whether BitLocker protects the disk of `folder`, as the shell of Windows tells every account.
#[cfg(windows)]
fn bitlocker(folder: &Path) -> Option<bool> {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = folder.components().next() else {
        return None;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return None;
    };
    let script = format!(
        "(New-Object -ComObject Shell.Application).NameSpace('{}:').Self.ExtendedProperty('System.Volume.BitLockerProtection')",
        char::from(letter)
    );
    let program = ornis_windows::windows_folder().ok()?;
    let ran = std::process::Command::new(program.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    protection(&String::from_utf8_lossy(&ran.stdout))
}

/// What `System.Volume.BitLockerProtection` says: 1 on, 2 off, 3 being encrypted, 4 being decrypted, 5 suspended,
/// 6 locked. Without that part of Windows it has no value.
#[cfg(any(windows, test))]
fn protection(written: &str) -> Option<bool> {
    match written.trim() {
        "1" | "3" | "6" => Some(true),
        "2" | "4" | "5" => Some(false),
        _ => None,
    }
}

/// What a computer in memory answers.
#[derive(Clone, Debug, Default)]
pub struct Told {
    /// The address of every name.
    pub address: Option<IpAddr>,
    /// Its own address in the network.
    pub own: Option<IpAddr>,
    /// The category of its network.
    pub category: Option<NetworkCategory>,
    /// Whether every two folders are on different disks.
    pub are_apart: Option<bool>,
    /// Whether its disk is encrypted.
    pub is_encrypted: Option<bool>,
    /// Whether it sleeps.
    pub sleeps: Option<bool>,
}

/// A computer in memory, for tests. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedComputer(Arc<Mutex<Told>>);

impl SimulatedComputer {
    /// What it answers, to be changed.
    pub fn told(&self) -> MutexGuard<'_, Told> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Computer for SimulatedComputer {
    fn resolved(&self, _host: &str) -> Option<IpAddr> {
        self.told().address
    }

    fn is_here(&self, address: IpAddr) -> bool {
        self.told().own == Some(address)
    }

    fn category(&self) -> Option<NetworkCategory> {
        self.told().category
    }

    fn are_apart(&self, _one: &Path, _other: &Path) -> Option<bool> {
        self.told().are_apart
    }

    fn is_encrypted(&self, _folder: &Path) -> Option<bool> {
        self.told().is_encrypted
    }

    fn sleeps(&self) -> Option<bool> {
        self.told().sleeps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ins_5_2_case_23_what_windows_says_of_the_encryption_of_a_disk() {
        assert_eq!(protection("1\r\n"), Some(true));
        assert_eq!(protection("2\r\n"), Some(false));
        assert_eq!(
            protection("5"),
            Some(false),
            "suspended: the key is in clear on the disk"
        );
        assert_eq!(protection(""), None);
        assert_eq!(protection("x"), None);
    }
}

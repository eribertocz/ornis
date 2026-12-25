//! What phase 1 looks at before it changes anything (INS-5.1): the version of the system, the free space, and
//! the ports, each failure with what a person needs to correct it.

use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_module::Layout;
use ornis_names::{ROOT_PORT, Service};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// The free space that an installation needs, without that of the data [Default] (INS-7.1).
pub const NEEDED_BYTES: u64 = 20_000_000_000;
/// The oldest GNU C library of the reference systems (DLV-2.3).
const NEEDED_LIBRARY: (u32, u32) = (2, 34);

/// A system that is older than the oldest reference one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldSystem {
    /// What is needed, such as `glibc 2.34`.
    pub needed: String,
    /// What there is.
    pub found: String,
}

/// What the checks read of a computer. What cannot be read stops nothing.
pub trait Computer: Send + Sync {
    /// The free bytes of the disk of the installation.
    fn free_bytes(&self) -> Option<u64>;

    /// The system, when it is older than the oldest reference one.
    fn old_system(&self) -> Option<OldSystem>;

    /// Whether Smart App Control of Windows 11 is on, which stops programs without a signature that it knows
    /// (INS-3.6); `None` where there is none.
    fn has_smart_app_control(&self) -> Option<bool>;
}

/// This computer, for the folders `layout`.
#[derive(Clone, Debug)]
pub struct ThisComputer {
    layout: Layout,
}

impl ThisComputer {
    /// This computer, for the folders `layout`.
    pub const fn new(layout: Layout) -> Self {
        Self { layout }
    }
}

/// The system of `written`, what `getconf GNU_LIBC_VERSION` writes, when it is too old.
fn old_library(written: &str) -> Option<OldSystem> {
    let version = written.trim().strip_prefix("glibc ")?;
    let mut numbers = version.split('.').map(|number| number.parse::<u32>().ok());
    let found = (numbers.next()??, numbers.next()??);
    (found < NEEDED_LIBRARY).then(|| OldSystem {
        needed: format!("glibc {}.{}", NEEDED_LIBRARY.0, NEEDED_LIBRARY.1),
        found: format!("glibc {}.{}", found.0, found.1),
    })
}

impl Computer for ThisComputer {
    fn free_bytes(&self) -> Option<u64> {
        use ornis_durable::{RoomSource, SystemRoom};
        // The folder of the data is not made yet: its disk is that of the first folder above that is.
        let folder = self.layout.data().ancestors().find(|folder| folder.exists())?;
        SystemRoom::new(folder).room().ok().map(|room| room.free)
    }

    fn old_system(&self) -> Option<OldSystem> {
        if !cfg!(target_os = "linux") {
            // An older Windows goes on with a warning (INS-5.4).
            return None;
        }
        let tool = Path::new("/usr/bin/getconf");
        let output = std::process::Command::new(tool)
            .arg("GNU_LIBC_VERSION")
            .env_clear()
            .output();
        old_library(&String::from_utf8_lossy(&output.ok()?.stdout))
    }

    fn has_smart_app_control(&self) -> Option<bool> {
        #[cfg(windows)]
        return ornis_windows::smart_app_control();
        #[cfg(not(windows))]
        None
    }
}

/// A computer in memory, for tests.
#[derive(Debug, Default)]
pub struct SimulatedComputer {
    /// The free bytes.
    pub free: Mutex<Option<u64>>,
    /// The system, when it is too old.
    pub old: Mutex<Option<OldSystem>>,
}

impl Computer for SimulatedComputer {
    fn free_bytes(&self) -> Option<u64> {
        *self.free.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn old_system(&self) -> Option<OldSystem> {
        self.old.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn has_smart_app_control(&self) -> Option<bool> {
        None
    }
}

impl Updater {
    /// Refuse a computer where the installation could not work, before anything changes.
    pub(crate) fn check_computer(&self) -> Result<(), Refusal> {
        if let Some(old) = self.computer.old_system() {
            return Err(Refusal::SystemVersion(old));
        }
        if let Some(free) = self.computer.free_bytes().filter(|free| *free < NEEDED_BYTES) {
            return Err(Refusal::Space(free));
        }
        let ports = std::iter::once(ROOT_PORT).chain(Service::ALL.map(Service::port));
        for port in ports {
            // Ports that cannot be read stop nothing.
            if let Ok(Some(holder)) = self.network.ports.holder(port)
                && !holder.is_own
            {
                return Err(Refusal::PortInUse(port, holder.name));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ins_5_1_a_library_older_than_that_of_every_reference_system() {
        for (written, is_old) in [
            ("glibc 2.31\n", true),
            ("glibc 2.33", true),
            ("glibc 2.34\n", false),
            ("glibc 2.39", false),
            ("glibc 3.0", false),
            ("musl", false),
            ("glibc x", false),
            ("", false),
        ] {
            assert_eq!(old_library(written).is_some(), is_old, "{written}");
        }
    }
}

//! What phase 1 reads of a computer before it changes anything (INS-5.1): its free space and its version.

use ornis_module::Layout;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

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

/// The bytes of memory of this computer; 0 when they are not known, so that each service has twice what
/// it needs (PRC-6.1).
pub fn memory_here() -> u64 {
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

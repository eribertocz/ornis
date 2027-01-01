//! The disks of this computer that a person may choose for the backups or for the seals (BKP-1.8, ARC-2.2).

use crate::network::checks::{Computer, ThisComputer};
use ornis_durable::{RoomSource, SystemRoom};
use ornis_module::{Layout, Owner};
use ornis_services::{may_be_chosen, system_folders};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// On which disk a folder is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// That of the system: one that fails takes both.
    System,
    /// Another one.
    Disk,
    /// Nobody can say it.
    Other,
}

impl Where {
    /// The word of the document.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Disk => "disk",
            Self::Other => "other",
        }
    }
}

/// What the console asks of the disks. It makes nothing and opens no file.
pub trait Disks: Send + Sync {
    /// The start of each disk that is there and where a backup may go, each once.
    fn connected(&self) -> Vec<PathBuf>;

    /// On which disk `folder` is.
    fn place_of(&self, folder: &Path) -> Where;

    /// The room that the disk of `folder` has left; `None` when it cannot be reached.
    fn free(&self, folder: &Path) -> Option<u64>;
}

/// Those of this computer, whose folders `layout` says.
pub struct SystemDisks(pub Layout);

/// The places of the table of the mounts `table` that are on a disk of this computer, each disk once.
#[cfg(any(target_os = "linux", test))]
fn places_of(table: &str) -> Vec<PathBuf> {
    let mut known = BTreeMap::new();
    for line in table.lines() {
        let Some((first, second)) = line.split_once(" - ") else {
            continue;
        };
        let (fields, source) = (first.split(' ').collect::<Vec<_>>(), second.split(' ').nth(1));
        let (Some(device), Some(root), Some(place)) = (fields.get(2), fields.get(3), fields.get(4)) else {
            continue;
        };
        // A folder that is shown again in another place, and the file of a disk, such as that of a package, are no disk.
        let is_disk = source.is_some_and(|source| source.starts_with("/dev/") && !source.starts_with("/dev/loop"));
        if is_disk && *root == "/" && !place.contains('\\') {
            known
                .entry((*device).to_owned())
                .or_insert_with(|| PathBuf::from(place));
        }
    }
    known.into_values().collect()
}

#[cfg(target_os = "linux")]
fn mounted() -> Vec<PathBuf> {
    std::fs::read_to_string("/proc/self/mountinfo").map_or_else(|_| Vec::new(), |table| places_of(&table))
}

/// The disks that have a letter.
#[cfg(windows)]
fn mounted() -> Vec<PathBuf> {
    let letters = ('A'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\")));
    letters.filter(|disk| disk.is_dir()).collect()
}

/// This system has no office door (INS-1.7).
#[cfg(not(any(target_os = "linux", windows)))]
const fn mounted() -> Vec<PathBuf> {
    Vec::new()
}

impl Disks for SystemDisks {
    fn connected(&self) -> Vec<PathBuf> {
        let system = system_folders();
        let mut places = mounted();
        places.retain(|place| place.is_dir() && may_be_chosen(place, &self.0, &system));
        places.sort();
        places
    }

    fn place_of(&self, folder: &Path) -> Where {
        match ThisComputer.are_apart(folder, &self.0.state(Owner::Ornis)) {
            Some(true) => Where::Disk,
            Some(false) => Where::System,
            None => Where::Other,
        }
    }

    fn free(&self, folder: &Path) -> Option<u64> {
        SystemRoom::new(folder).room().ok().map(|room| room.free)
    }
}

/// Those of a computer in memory, for tests. Its copies are the same.
#[derive(Clone, Default)]
pub struct SimulatedDisks(Arc<Mutex<BTreeMap<PathBuf, (Where, u64)>>>);

impl SimulatedDisks {
    /// Connect a disk at `place`, with `free` bytes.
    pub fn connect(&self, place: impl Into<PathBuf>, at: Where, free: u64) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert(place.into(), (at, free));
    }

    fn of(&self, folder: &Path) -> Option<(Where, u64)> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .iter()
            .find(|(place, _)| folder.starts_with(place))
            .map(|(_, disk)| *disk)
    }
}

impl Disks for SimulatedDisks {
    fn connected(&self) -> Vec<PathBuf> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.keys().cloned().collect()
    }

    fn place_of(&self, folder: &Path) -> Where {
        self.of(folder).map_or(Where::Other, |(at, _)| at)
    }

    fn free(&self, folder: &Path) -> Option<u64> {
        self.of(folder).map(|(_, free)| free)
    }
}

#[cfg(test)]
mod tests {
    use super::places_of;
    use std::path::PathBuf;

    #[test]
    fn bkp_1_8_only_a_disk_is_offered_and_each_once() {
        let table = "22 1 8:2 / / rw - ext4 /dev/sda2 rw\n\
            23 22 0:21 / /proc rw - proc proc rw\n\
            30 22 8:17 / /mnt/copies rw - ext4 /dev/sdb1 rw\n\
            31 22 8:17 /a /srv/again rw - ext4 /dev/sdb1 rw\n\
            32 22 8:17 / /srv/twice rw - ext4 /dev/sdb1 rw\n\
            33 22 7:1 / /snap/one/1 ro - squashfs /dev/loop1 ro\n\
            34 22 0:50 / /mnt/share rw - nfs server:/backups rw\n\
            a line of another form";
        assert_eq!(places_of(table), ["/mnt/copies", "/"].map(PathBuf::from));
    }
}

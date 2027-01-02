//! The door to the folder of the copies, on a disk of a person (ARC-2.2).

use ornis_durable::{Disk, DiskError, FileName, SystemDisk, replace};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The folder of the seals inside the one that a person chose (PRC-5.2, operation 8).
pub const OWN_FOLDER: &str = "ornis-seals";
/// That of the record of `ornis` in it; each module has one of its own (BKP-4.5).
const OF_ORNIS: &str = "ornis";

/// The folders that a person chose for the seals.
pub trait SealFolders: Send + Sync {
    /// Keep the new file `name` with `content` in the folder of `ornis` of `chosen`. The same file again is no error, and one
    /// with another content is never replaced: it is a [`DiskError::Failed`], which no permission changes. [`DiskError::Missing`] and
    /// [`DiskError::Refused`] say that the folder is not there, or that `ornis` may not write in it.
    fn keep(&self, chosen: &Path, name: &FileName, content: &[u8]) -> Result<(), DiskError>;

    /// Whether `ornis` uses a folder that it was just given only once it starts again, as its unit on Linux.
    fn are_given_at_a_start(&self) -> bool;

    /// The names that it has.
    fn names(&self, chosen: &Path) -> Result<Vec<FileName>, DiskError>;
}

/// Keep the new file `name` in `disk`.
fn keep_new(disk: &dyn Disk, name: &FileName, content: &[u8]) -> Result<(), DiskError> {
    match disk.read(name)? {
        Some(known) if known == content => Ok(()),
        Some(_) => Err(DiskError::Failed(ErrorKind::AlreadyExists)),
        None => replace(disk, name, content),
    }
}

fn names_of(disk: &dyn Disk) -> Result<Vec<FileName>, DiskError> {
    Ok(disk.files()?.into_iter().map(|(name, _)| name).collect())
}

/// Make the folder `path`, closed to every other account.
#[cfg(unix)]
fn make_closed(path: &Path) -> std::io::Result<()> {
    std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(path)
}

/// Make the folder `path`, which takes the permissions of the one that the updater gave.
#[cfg(not(unix))]
fn make_closed(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir(path)
}

/// Those of this computer.
#[derive(Clone, Copy, Debug)]
pub struct SystemSealFolders;

impl SystemSealFolders {
    /// The folder of `ornis`, made the first time inside the one that the updater gave it. No link is followed to it.
    fn folder(chosen: &Path) -> Result<SystemDisk, DiskError> {
        let is_folder = |path: &Path| Ok::<bool, DiskError>(std::fs::symlink_metadata(path)?.is_dir());
        let given = chosen.join(OWN_FOLDER);
        is_folder(&given)?.then_some(()).ok_or(DiskError::Missing)?;
        let own = given.join(OF_ORNIS);
        match make_closed(&own) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error.into()),
            _ => {}
        }
        is_folder(&own)?.then_some(()).ok_or(DiskError::Refused)?;
        Ok(SystemDisk::new(own))
    }
}

impl SealFolders for SystemSealFolders {
    fn keep(&self, chosen: &Path, name: &FileName, content: &[u8]) -> Result<(), DiskError> {
        keep_new(&Self::folder(chosen)?, name, content)
    }

    fn are_given_at_a_start(&self) -> bool {
        cfg!(target_os = "linux")
    }

    fn names(&self, chosen: &Path) -> Result<Vec<FileName>, DiskError> {
        names_of(&Self::folder(chosen)?)
    }
}

/// Those of a computer in memory, for tests. Its copies are the same.
#[derive(Clone, Default)]
pub struct SimulatedSealFolders {
    known: Arc<Mutex<BTreeMap<PathBuf, ornis_durable::SimulatedDisk>>>,
    closed: Arc<Mutex<BTreeSet<PathBuf>>>,
    at_once: Arc<AtomicBool>,
}

impl SimulatedSealFolders {
    /// Connect a disk with the folder of the seals of `chosen`.
    pub fn connect(&self, chosen: impl Into<PathBuf>, disk: ornis_durable::SimulatedDisk) {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert(chosen.into(), disk);
    }

    /// Let nobody write in the folder of `chosen`, as in one that a unit sees and may not change, or let it again.
    pub fn close(&self, chosen: impl Into<PathBuf>, is_closed: bool) {
        let (mut closed, chosen) = (
            self.closed.lock().unwrap_or_else(PoisonError::into_inner),
            chosen.into(),
        );
        if is_closed {
            closed.insert(chosen);
        } else {
            closed.remove(&chosen);
        }
    }

    /// Give each folder at once, as Windows does.
    pub fn give_at_once(&self) {
        self.at_once.store(true, Ordering::SeqCst);
    }

    /// Take the disk of `chosen` out.
    pub fn take_out(&self, chosen: &Path) {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).remove(chosen);
    }

    fn of(&self, chosen: &Path) -> Result<ornis_durable::SimulatedDisk, DiskError> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(chosen).cloned().ok_or(DiskError::Missing)
    }
}

impl SealFolders for SimulatedSealFolders {
    fn keep(&self, chosen: &Path, name: &FileName, content: &[u8]) -> Result<(), DiskError> {
        let is_closed = |closed: &BTreeSet<PathBuf>| closed.contains(chosen);
        if is_closed(&self.closed.lock().unwrap_or_else(PoisonError::into_inner)) {
            return Err(DiskError::Refused);
        }
        keep_new(&self.of(chosen)?, name, content)
    }

    /// As on Linux, whatever the computer of the test is, unless [`give_at_once`](Self::give_at_once).
    fn are_given_at_a_start(&self) -> bool {
        !self.at_once.load(Ordering::SeqCst)
    }

    fn names(&self, chosen: &Path) -> Result<Vec<FileName>, DiskError> {
        names_of(&self.of(chosen)?)
    }
}

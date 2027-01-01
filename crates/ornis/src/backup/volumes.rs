//! The door to the folder of the backups, on a disk of a person (ARC-2.2).

use ornis_durable::{
    Disk, DiskError, FileName, Room, RoomSource, SimulatedDisk, SimulatedRoom, SystemDisk, SystemRoom,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The folder of the backups inside the one that a person chose (PRC-5.2, operation 8).
pub const OWN_FOLDER: &str = "ornis-backups";

/// A file that is being written.
pub trait Unfinished: Write + Send {
    /// Bring it whole to the disk.
    fn finish(self: Box<Self>) -> Result<(), DiskError>;
}

/// The folders that a person chose for the backups.
pub trait Volumes: Send + Sync {
    /// The folder of the backups in `chosen`: neither is made here, and one that is not there is [`DiskError::Missing`].
    fn folder(&self, chosen: &Path) -> Result<Arc<dyn Disk>, DiskError>;

    /// The room of its disk.
    fn room(&self, chosen: &Path) -> Result<Room, DiskError>;

    /// Write the file `name` of it from its first byte; what it held is lost.
    fn create(&self, chosen: &Path, name: &FileName) -> Result<Box<dyn Unfinished>, DiskError>;
}

/// Those of this computer.
#[derive(Clone, Copy, Debug)]
pub struct SystemVolumes;

struct SystemFile(std::fs::File);

impl Write for SystemFile {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Unfinished for SystemFile {
    fn finish(self: Box<Self>) -> Result<(), DiskError> {
        Ok(self.0.sync_all()?)
    }
}

impl Volumes for SystemVolumes {
    fn folder(&self, chosen: &Path) -> Result<Arc<dyn Disk>, DiskError> {
        let folder = chosen.join(OWN_FOLDER);
        let is_there = std::fs::symlink_metadata(&folder)?.is_dir();
        is_there.then_some(()).ok_or(DiskError::Missing)?;
        Ok(Arc::new(SystemDisk::new(folder)))
    }

    fn room(&self, chosen: &Path) -> Result<Room, DiskError> {
        SystemRoom::new(chosen.join(OWN_FOLDER)).room()
    }

    fn create(&self, chosen: &Path, name: &FileName) -> Result<Box<dyn Unfinished>, DiskError> {
        let path = chosen.join(OWN_FOLDER).join(name.as_str());
        // A new file, so that nothing that has the name is written through.
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        Ok(Box::new(SystemFile(options.open(path)?)))
    }
}

/// One folder in memory, and the room of its disk.
type Simulated = (SimulatedDisk, SimulatedRoom);

/// Those of a computer in memory, for tests. Its copies are the same.
#[derive(Clone, Default)]
pub struct SimulatedVolumes(Arc<Mutex<Connected>>);

/// The folders that are there, and every path that was looked at.
#[derive(Default)]
struct Connected {
    folders: BTreeMap<PathBuf, Simulated>,
    seen: BTreeSet<PathBuf>,
}

impl SimulatedVolumes {
    fn known(&self) -> MutexGuard<'_, Connected> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Connect a disk with the folder of the backups of `chosen`, which takes the place of any other.
    pub fn connect(&self, chosen: impl Into<PathBuf>, disk: SimulatedDisk, room: SimulatedRoom) {
        self.known().folders.insert(chosen.into(), (disk, room));
    }

    /// Take the disk of `chosen` out.
    pub fn take_out(&self, chosen: &Path) {
        self.known().folders.remove(chosen);
    }

    /// Every path that was looked at until now.
    pub fn seen(&self) -> BTreeSet<PathBuf> {
        self.known().seen.clone()
    }

    fn of(&self, chosen: &Path) -> Result<Simulated, DiskError> {
        let mut known = self.known();
        known.seen.insert(chosen.to_owned());
        known.folders.get(chosen).cloned().ok_or(DiskError::Missing)
    }
}

/// A file in memory, which its disk has once it is finished: until then, only its beginning.
struct SimulatedFile {
    disk: SimulatedDisk,
    name: FileName,
    bytes: Vec<u8>,
}

impl Write for SimulatedFile {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Unfinished for SimulatedFile {
    fn finish(self: Box<Self>) -> Result<(), DiskError> {
        self.disk.write(&self.name, &self.bytes)
    }
}

impl Volumes for SimulatedVolumes {
    fn folder(&self, chosen: &Path) -> Result<Arc<dyn Disk>, DiskError> {
        Ok(Arc::new(self.of(chosen)?.0))
    }

    fn room(&self, chosen: &Path) -> Result<Room, DiskError> {
        self.of(chosen)?.1.room()
    }

    fn create(&self, chosen: &Path, name: &FileName) -> Result<Box<dyn Unfinished>, DiskError> {
        let (disk, _) = self.of(chosen)?;
        disk.write(name, b"")?;
        Ok(Box::new(SimulatedFile {
            disk,
            name: name.clone(),
            bytes: Vec::new(),
        }))
    }
}

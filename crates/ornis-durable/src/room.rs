//! The free room of a disk (PRC-8.2, PRC-8.3).

use crate::disk::DiskError;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The room of the disk that holds a folder, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// What the account of `ornis` may still write.
    pub free: u64,
    /// The size of the disk.
    pub total: u64,
}

/// Where the free room of the disk of a folder is read.
pub trait RoomSource: Send + Sync {
    /// The room now.
    fn room(&self) -> Result<Room, DiskError>;
}

/// The disk that holds a folder of this computer.
#[derive(Clone, Debug)]
pub struct SystemRoom {
    folder: PathBuf,
}

impl SystemRoom {
    /// The disk of `folder`, which already exists.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }
}

impl RoomSource for SystemRoom {
    #[cfg(unix)]
    fn room(&self) -> Result<Room, DiskError> {
        let disk = rustix::fs::statvfs(&self.folder).map_err(|error| DiskError::from(error.kind()))?;
        Ok(Room {
            free: disk.f_bavail.saturating_mul(disk.f_frsize),
            total: disk.f_blocks.saturating_mul(disk.f_frsize),
        })
    }

    #[cfg(windows)]
    fn room(&self) -> Result<Room, DiskError> {
        let (free, total) = ornis_windows::disk_room(&self.folder)?;
        Ok(Room { free, total })
    }
}

/// The room a test sets. Its copies share the same room.
#[derive(Clone, Debug)]
pub struct SimulatedRoom {
    room: Arc<Mutex<Result<Room, DiskError>>>,
}

impl SimulatedRoom {
    /// A disk with this room.
    pub fn new(room: Room) -> Self {
        Self {
            room: Arc::new(Mutex::new(Ok(room))),
        }
    }

    /// What the next readings give.
    pub fn set(&self, room: Result<Room, DiskError>) {
        *self.room.lock().unwrap_or_else(PoisonError::into_inner) = room;
    }
}

impl RoomSource for SimulatedRoom {
    fn room(&self) -> Result<Room, DiskError> {
        *self.room.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

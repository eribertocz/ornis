//! The free room of a disk (PRC-8.2, PRC-8.3).

use crate::disk::DiskError;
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

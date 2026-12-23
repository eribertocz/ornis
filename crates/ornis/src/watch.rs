//! What `ornis` looks at every minute: the room of its disks (PRC-8.2) and the clock (PRC-4.4).

use crate::state::State;
use ornis_clock::{Clock, Monotonic};
use ornis_durable::RoomSource;
use ornis_notices::{Board, Cause, DiskLevel, disk_level};
use ornis_schedule::{ClockCheck, ClockWatch};
use std::sync::Arc;

/// A folder of the programs, the state or the logs, and the disk that holds it.
#[derive(Clone)]
pub struct WatchedFolder {
    /// The folder, as a person reads it.
    pub folder: String,
    /// Its disk.
    pub disk: Arc<dyn RoomSource>,
}

/// The watch between two looks.
pub struct Watch {
    folders: Vec<WatchedFolder>,
    clock: ClockWatch,
    /// The notices as the state folder has them.
    kept: Board,
}

impl Watch {
    /// A watch of `folders` that starts from what `state` remembers.
    pub fn new(folders: Vec<WatchedFolder>, state: &State) -> Self {
        Self {
            folders,
            clock: ClockWatch::after_start(state.memory.trusted()),
            kept: state.board.clone(),
        }
    }

    /// Look once: the notices follow what is found, and are kept when they changed. Notices that
    /// could not be kept, on a full disk for example, are kept at the next look.
    pub fn look(&mut self, state: &mut State, clock: &dyn Clock, monotonic: &dyn Monotonic) {
        let now = clock.now();
        for watched in &self.folders {
            // A room that cannot be read says nothing: the notice stays as it was.
            let Ok(room) = watched.disk.room() else { continue };
            let cause = |level| Cause::DiskRoom {
                folder: watched.folder.clone(),
                level,
            };
            match disk_level(room) {
                Some(level) => state.board.found(cause(level), now),
                None => state.board.solved(&cause(DiskLevel::Low)),
            }
        }
        if self.clock.check(clock, monotonic) == ClockCheck::Moved {
            state.board.found(Cause::ClockMoved, now);
        }
        if state.board != self.kept && state.board.keep(state.disk.as_ref()).is_ok() {
            self.kept = state.board.clone();
        }
    }
}

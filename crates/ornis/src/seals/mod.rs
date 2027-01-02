//! The outside copy of the head of the record (BKP-4): the stamps of two services, or a folder on another disk. The seals of
//! Accipiter are its own (OPEN-10).

mod choosing;
mod copying;
mod folder;
mod installed;
mod running;
mod stamps;
mod system_roots;
mod way;
mod wishes;

pub use choosing::{Chosen, NotTurnedOn, SEALS_SETTING, TurnedOn};
pub use copying::{Copies, Kind, NotCopied, SealDoors};
pub use folder::{OWN_FOLDER, SealFolders, SimulatedSealFolders, SystemSealFolders};
pub use installed::{copies_of, doors_of, seals_of};
pub use running::{CopyInUse, RunningSeals};
pub use stamps::{KeptStamp, STAMPS_FILE, StampsFile, altered_by_a_stamp};
pub use system_roots::StoredRoots;
pub use way::StampsElsewhere;
pub use wishes::{SealWishes, Unwanted};

//! Restoring a backup (BKP-5): `ornis` decides the order, and what of the people and of the keys is done again. The backup
//! helper puts each thing in its place and brings it back when a step fails.
//!
//! While it goes on nothing else of `ornis` may have the state in its memory: the program ends what follows it, restores,
//! and reads everything again.

mod access;
mod after;
mod answers;
mod archive;
mod archives;
mod assistant;
mod desk;
mod doors;
mod driving;
mod file;
mod placing;
mod putting;
mod restores;
mod steps;
mod waits;

pub use after::{After, OfPeople};
pub use archives::NotDeleted;
pub use assistant::RESTORE_TASK;
pub use desk::{Desk, Order, Tell, Told};
pub use doors::{CopyOutside, Reopen, Reopened, RestoreDoors};
pub use driving::{Driven, drive, restores_of};
pub(crate) use driving::{Left, alone, in_a_thread};
pub use file::{Found, HowFar, NotRead, Source, Typed};
pub use restores::{Allowed, NotRestored, Restored, Restores};
pub use waits::{Waits, WaitsFor};

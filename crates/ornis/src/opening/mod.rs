//! Opening an installation of one computer to other devices (NET-1.6), with the same name and every passkey.
//!
//! While it goes on nothing else of `ornis` may have the old address in its memory: the program ends what follows the
//! installation, opens it, and reads everything again, as in a restore.

mod desk;
mod driving;
mod files;
mod openings;
mod steps;

pub use desk::{Desk, Tell};
pub(crate) use driving::{drive, openings_of};
pub use openings::{NotOpened, OPENING_TASK, OpeningDoors, Openings};

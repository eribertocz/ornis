//! What is behind the console (ADM-2): each operation of its interface reaches the door that does it, and no second one of
//! anything is here. The console itself, its sessions and its orders are of `ornis-console`.

mod address;
mod backing;
mod behind;
mod cleaning;
mod copies;
mod desk;
mod drawn;
mod entering;
mod home;
mod installed;
mod invitations;
mod keys;
mod meanwhile;
mod moment;
mod notices;
mod of_company;
mod operations;
mod own_passkeys;
mod people;
mod pieces;
mod reached;
mod recorded;
mod report;
mod seals;
mod serving;
mod starting;
mod steps;
mod stopping;
mod tasks;
mod versions;
mod wishes;

pub use behind::{Assistance, Behind, READY_WITHIN, Reached, Shown, Surroundings, Told};
pub use cleaning::Cleaner;
pub use desk::Desk;
pub use entering::{Bundled, Entrance};
pub(crate) use installed::Started;
pub use keys::NewKey;
pub use meanwhile::Meanwhile;
pub use of_company::{OfCompany, Ways};
pub use operations::done;
pub use pieces::{Piece, Pieces, Probe, ProgramProbe, SimulatedProbe, Standing};
pub use seals::Sealing;
pub use serving::{ConsolePart, Listen, Place};
pub(crate) use tasks::engine_of;
pub use tasks::{BegunTasks, Tasks};

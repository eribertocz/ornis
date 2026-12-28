//! The change of the keys of an installation (SEC-5): who holds each one, and in which order they change.
//!
//! Every key is held by a program that `ornis` asks, and each kind of key is one door, [`Changed`]: its new value is made and
//! tried beside the earlier one, which comes back when anything fails, and is forgotten only once every new one works. What
//! has no way back is a [`Finished`]: it comes after everything that may fail for a reason of a person, and from the first one
//! on the rotation is only finished. So an interrupted one ends with every key new, or with every key as before.
#![forbid(unsafe_code)]

mod door;
mod order;
mod simulated;

pub use door::{Changed, Done, Finished, KeyError, Pause};
pub use order::{Order, Part};
pub use simulated::{KeyFault, SimulatedKey, SimulatedKeys};

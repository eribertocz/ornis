//! The door of the public authority (NET-3.9), through ACME (RFC 8555) and its renewal information (RFC 9773).
//!
//! [`AcmeAuthority`] is all that the rest of `ornis` knows of it. An authority may be hostile or broken: every address
//! that it gives is `https` and of the host of its directory, or nothing is asked of it; every answer has a limit; and a
//! certificate that it gives is checked by whoever uses it. Nothing here opens a connection: the program gives the way
//! ([`Transport`]).
#![forbid(unsafe_code)]

mod authority;
mod client;
mod directory;
mod exchange;
mod guarded;
mod mark;
mod simulated;
mod wait;

pub use authority::{Account, AcmeAuthority, AcmeError, OrderStep, Window};
pub use client::AcmeClient;
pub use directory::Directory;
pub use exchange::{Answer, Exchanging, NoAnswer, Request, Transport};
pub use mark::mark_of;
pub use simulated::{SimulatedAuthority, SimulatedFault};
pub use wait::{LONGEST_WAIT, wait_until};

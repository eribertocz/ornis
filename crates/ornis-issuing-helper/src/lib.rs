//! The issuing helper (PRC-5.3): the one program that reads the intermediate key of the local authority. It
//! signs leaves for the names of its installation, holds the root key only until it is sealed to the
//! recovery key (NET-2.9), and opens no connection.
//!
//! It never trusts who calls. `ornis` asks for the authority and its keys, and only the updater for a leaf,
//! so that an `ornis` that was taken over gets no certificate for a key of its own.
#![forbid(unsafe_code)]

mod helper;
mod kept;
mod message;
#[cfg(any(target_os = "linux", windows))]
mod serving;

pub use helper::{Helper, Refusal};
pub use kept::{AUTHORITY_FILE, Kept, KeptAuthority, ROOT_KEY_PREFIX};
pub use message::{Answer, Ask, Asker, Authority, Outcome, Request, Typed, parse};
#[cfg(any(target_os = "linux", windows))]
pub use serving::serve_here;

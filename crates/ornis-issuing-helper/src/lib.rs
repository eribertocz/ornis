//! The issuing helper (PRC-5.3): the one program that reads the intermediate key of the local authority. It
//! signs leaves for the names of its installation, holds the root key only until it is sealed to the
//! recovery key (NET-2.9). It also holds the key of the permission to write in the domain, and with it writes the
//! challenge records of the same names (NET-3.7, NET-3.8): its one connection is to the DNS server of the customer.
//!
//! It never trusts who calls. `ornis` asks for the authority and its keys, and only the updater for a leaf,
//! so that an `ornis` that was taken over gets no certificate for a key of its own.
#![forbid(unsafe_code)]

mod challenges;
mod dns;
mod domain;
mod helper;
mod kept;
mod message;
mod permission;
mod rotation;
#[cfg(any(target_os = "linux", windows))]
mod serving;
mod simulated_dns;

pub use challenges::{CHALLENGES_FILE, Challenges};
pub use dns::{DnsError, DnsServer, SignedDns, reads_an_answer};
pub use domain::Domain;
pub use helper::{Helper, Refusal};
pub use kept::{AUTHORITY_FILE, EarlierAuthority, Kept, KeptAuthority, ROOT_KEY_PREFIX};
pub use message::{Answer, Ask, Asker, Authority, Outcome, Request, Typed, parse};
pub use permission::{Checked, KeptPermission, PERMISSION_FILE, Permission, ToldPermission};
#[cfg(any(target_os = "linux", windows))]
pub use serving::serve_here;
pub use simulated_dns::{DnsFault, SimulatedDns};

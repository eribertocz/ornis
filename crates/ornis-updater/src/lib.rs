//! The updater (PRC-5.2): one small service with the rights of the system and a closed list of
//! operations. It never trusts `ornis`, which has fewer rights: it checks every request by itself,
//! opens no connection, copies and verifies what it installs, and writes only in places that the
//! release sheets declare.
//!
//! Its operations with steps have a journal, so that a power cut leaves nothing half done (PRC-5.5).
#![forbid(unsafe_code)]

mod certificate;
mod checks;
mod chosen;
mod computer;
mod installing;
mod leaf;
mod message;
mod network;
mod opening;
#[cfg(any(target_os = "linux", windows))]
mod own;
#[cfg(not(any(target_os = "linux", windows)))]
mod own_none;
mod provider;
mod refusal;
mod restored;
mod rotated;
mod secrets;
#[cfg(target_os = "linux")]
mod service_linux;
#[cfg(windows)]
mod service_windows;
mod serving;
mod staged;
mod updater;

pub use checks::NEEDED_BYTES;
pub use computer::{platform_here, verifier_here};
pub use installing::COPIES;
pub use leaf::{HelperAnswer, HelperIssuer, LeafIssuer};
pub use message::{Action, Address, Answer, Operation, Outcome, Period, Request, Secret, Told, Usage, parse};
pub use network::NetworkDoors;
pub use ornis_services::{
    Computer, OldSystem, SimulatedComputer, ThisComputer, is_in_a_disk, layout_here, may_be_chosen,
};
pub use ornis_updater_files::{
    ADDRESS_FILE, AddressRecord, Asked, INSTALLED_FILE, Installed, JOURNAL_FILE, Journal, Kept, PERMISSION_FILE,
    RENEWAL_FILE, Renewal, Rule, SIGNING_KEYS_FILE, SigningKeys, Step, TABLE_FILE, Task, Trust,
};
#[cfg(any(target_os = "linux", windows))]
pub use own::updater_here;
#[cfg(not(any(target_os = "linux", windows)))]
pub use own_none::updater_here;
pub use refusal::Refusal;
pub use restored::SignedBy;
pub use secrets::SecretText;
#[cfg(target_os = "linux")]
pub use service_linux::serve_here;
#[cfg(windows)]
pub use service_windows::serve_here;
pub use serving::{Settling, serve_calls};
pub use staged::{Leftovers, RowSource, StagedRow, VerifiedRow};
pub use updater::Updater;

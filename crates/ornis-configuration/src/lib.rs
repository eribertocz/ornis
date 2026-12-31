//! The configuration of `ornis` (CFG): the keys of `ornis.toml` and of the answers file, which
//! share one schema, with their forms and their defaults.
//!
//! A problem names its key and never the value, which may be a secret written by mistake
//! (CFG-1.2).
#![forbid(unsafe_code)]

mod address;
mod devices;
mod keys;
mod outside_copy;
mod problem;
mod ranges;
mod restored;
mod schema;
mod values;
mod written;

pub use address::{DnsName, DnsServer, Host, HttpsAddress, MailServer, SecretReference, StampAddress};
pub use devices::{devices_written, with_devices};
pub use outside_copy::with_outside_copy;
pub use problem::{ConfigurationError, Problem};
pub use ranges::NetworkRange;
pub use restored::{OF_THIS_COMPUTER, restored};
pub use schema::{Address, Backup, Identity, Installation, Mail, Network, RoleGroups, Seals};
pub use schema::{CONFIGURATION_FILE, Configuration, KEYS};
pub use values::{AddressKind, Devices, DnsKeyAlgorithm, IdentityPath, InstallationName, MailSecurity, OutsideCopy};

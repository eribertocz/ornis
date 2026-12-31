//! What an installation has of each module, decided from its release sheet alone (ARC-2.4): its
//! folders (PRC-5.9), its service and the services of its commands (PRC-1.1), the order of the
//! start (PRC-2.4), its configuration (DLV-6.6 to DLV-6.8), its secret places (DLV-6.4, PRC-5.7), its
//! memory limit (PRC-6.1) and whether it may start (PRC-7.3, PRC-7.8).
//!
//! Everything here is decided and nothing is done: the doors and the programs do it.
#![forbid(unsafe_code)]

mod bindings;
mod folders;
mod hold;
mod keys;
mod layout;
mod memory;
mod name;
mod pause_page;
mod provider;
mod role;
mod secrets;
mod service;
mod services;
mod shared;

pub use bindings::{BindingError, Configuration, Issuer, Values, configuration_of, listening_of};
pub use folders::{Folder, Purpose, folders_of, provider_folders};
pub use hold::{Hold, Pause, may_start};
pub use layout::{Layout, System};
pub use memory::memory_limits;
pub use name::{NameError, Owner, ServiceName};
pub use pause_page::page_setting;
pub use provider::{
    PROVIDER_PROGRAM, PROVIDER_SETTINGS, ProviderPlace, ProviderSettings, ROTATE_KEY, own_secret, provider_program,
    provider_secret,
};
pub use role::{Role, Service};
pub use secrets::{IssuerIdentifier, SecretKind, SecretPlace, issuer_secret, secret_places};
pub use service::{HOSTED_VERSION, Hosted, HostedSettings, NewCertificate};
pub use services::Installation;
pub use shared::NotMerged;

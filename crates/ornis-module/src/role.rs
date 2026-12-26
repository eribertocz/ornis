//! What each service of an installation is, and what the service manager has to know of it.

use crate::name::{Owner, ServiceName};
use crate::service::Hosted;
use std::path::PathBuf;

/// What a service is in the installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The updater, with the rights of the system.
    Updater,
    /// `ornis`.
    Ornis,
    /// The issuing helper.
    IssuingHelper,
    /// The service of a module, or of a tool with `commands.serve`: it starts with the computer.
    Module,
    /// One command of a module, run on demand.
    Command,
}

/// One service, as the service manager has to know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    /// Its name.
    pub name: ServiceName,
    /// What it is.
    pub role: Role,
    /// Whose service it is.
    pub owner: Owner,
    /// What the service host runs; for the updater, which nothing hosts, its own program.
    pub hosted: Hosted,
    /// The folders that it may write: nothing else.
    pub writes: Vec<PathBuf>,
    /// The groups, besides its own, whose folders it may read or write (Linux).
    pub groups: Vec<String>,
    /// Whether another account reads one of its places: that of another module (DLV-6.8), or that of `ornis` the
    /// configuration that both write (DLV-6.11).
    pub is_read: bool,
    /// Whether it listens on a port that Linux keeps for the system, below 1024: Ceyx on 443 (NET-4.2), and
    /// `ornis` on 80 (NET-4.5).
    pub has_low_port: bool,
    /// How many seconds a command may take; `None` for one without a limit.
    pub longest_seconds: Option<u16>,
}

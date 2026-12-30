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
    /// The backup helper, with the rights of the system.
    BackupHelper,
    /// The service of a module, or of a tool with `commands.serve`: it starts with the computer.
    Module,
    /// One command of a module, run on demand.
    Command,
    /// The page of a pause, in the place of Ceyx: it runs on demand until it is stopped, and anybody of the network
    /// reaches it (NET-4.7).
    PausePage,
}

impl Role {
    /// Whether nothing starts it but who needs it: not the start of the computer.
    pub const fn is_on_demand(self) -> bool {
        matches!(self, Self::Command | Self::PausePage)
    }

    /// Whether it runs its own program with the account of the system, and not in the service host.
    pub const fn is_of_the_system(self) -> bool {
        matches!(self, Self::Updater | Self::BackupHelper)
    }

    /// Whether it does for `ornis` what `ornis` has no right to do: `ornis` neither starts nor stops it (PRC-5.2,
    /// operation 6).
    pub const fn is_a_helper(self) -> bool {
        self.is_of_the_system() || matches!(self, Self::IssuingHelper)
    }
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
    /// The only files of its owner that it may read, for a service that sees nothing else of it; none for any other.
    pub only_reads: Vec<PathBuf>,
    /// How many seconds a command may take; `None` for one without a limit.
    pub longest_seconds: Option<u16>,
}

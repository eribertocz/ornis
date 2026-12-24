//! Why an operation did not end.

use crate::message::{Answer, Outcome};
use ornis_durable::DocumentError;
use ornis_findings::Code;
use ornis_random::RandomnessError;
use ornis_services::SystemError;
use std::fmt;
use std::path::PathBuf;

/// Why the updater refused an operation, or what failed in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The message is none of the list (PRC-5.2).
    Invalid,
    /// The operation comes in a later version.
    NotInThisVersion,
    /// The operation is not one of this system.
    NotOnThisSystem,
    /// An operation of the updater itself is not settled (PRC-5.5).
    Unsettled,
    /// There is no installed row.
    NotInstalled,
    /// There is one already.
    AlreadyInstalled,
    /// This service, module, key or place is not one of the installation.
    Unknown,
    /// This generated secret exists, and is never replaced (PRC-5.7).
    SecretExists,
    /// This file is damaged, missing or not from who it should (INS-1.3).
    Unverified(String),
    /// The row may not be installed: it was withdrawn, or it is not for this system.
    RowRefused,
    /// This folder was already there and is not of the system (PRC-5.9).
    FolderTaken(PathBuf),
    /// The folder chosen cannot be used (PRC-5.2, operation 8).
    FolderRefused,
    /// The service manager, a folder or a program failed.
    System(SystemError),
    /// What the updater keeps could not be read or written.
    Kept(DocumentError),
    /// The source of randomness failed.
    Randomness,
}

impl From<SystemError> for Refusal {
    fn from(error: SystemError) -> Self {
        match error {
            SystemError::Taken(folder) => Self::FolderTaken(folder),
            other => Self::System(other),
        }
    }
}

impl From<DocumentError> for Refusal {
    fn from(error: DocumentError) -> Self {
        Self::Kept(error)
    }
}

impl From<RandomnessError> for Refusal {
    fn from(_: RandomnessError) -> Self {
        Self::Randomness
    }
}

impl Refusal {
    /// The word for it, and whether something may have changed.
    const fn told(&self) -> (Outcome, &'static str) {
        use Outcome::{Failed, Refused};
        match self {
            Self::Invalid => (Refused, "invalid"),
            Self::NotInThisVersion => (Refused, "not-in-this-version"),
            Self::NotOnThisSystem => (Refused, "not-on-this-system"),
            Self::Unsettled => (Refused, "unsettled"),
            Self::NotInstalled => (Refused, "not-installed"),
            Self::AlreadyInstalled => (Refused, "already-installed"),
            Self::Unknown => (Refused, "unknown"),
            Self::SecretExists => (Refused, "secret-exists"),
            Self::Unverified(_) => (Refused, "unverified"),
            Self::RowRefused => (Refused, "row-refused"),
            Self::FolderTaken(_) => (Refused, "folder-taken"),
            Self::FolderRefused => (Refused, "folder-refused"),
            Self::System(_) => (Failed, "system"),
            Self::Kept(_) => (Failed, "kept"),
            Self::Randomness => (Failed, "randomness"),
        }
    }

    /// The code of the registry, when it has one.
    pub const fn code(&self) -> Option<Code> {
        match self {
            Self::Unverified(_) => Some(Code::InstallUnverified),
            Self::FolderTaken(_) => Some(Code::InstallFolderTaken),
            Self::FolderRefused => Some(Code::FolderRefused),
            _ => None,
        }
    }

    /// The answer that says it. It holds no path and no text of the message.
    pub fn answer(&self) -> Answer {
        let (outcome, reason) = self.told();
        Answer::new(outcome, Some(reason), self.code().map(Code::as_str))
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // For whoever looks for the cause in the log: names of folders and of tools, never a secret.
        match self {
            Self::System(error) => write!(formatter, "{}, {error}", self.told().1),
            Self::Kept(error) => write!(formatter, "{}, {error}", self.told().1),
            _ => formatter.write_str(self.told().1),
        }
    }
}

impl std::error::Error for Refusal {}

//! Why an operation did not end.

use crate::message::{Answer, Outcome, Told};
use ornis_certificates::{Invalid, NotPlaced};
use ornis_durable::DocumentError;
use ornis_findings::Code;
use ornis_random::RandomnessError;
use ornis_services::{OldSystem, SystemError, Unfit};
use std::fmt;
use std::net::IpAddr;
use std::path::PathBuf;

/// Why the updater refused an operation, or what failed in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The message is none of the list (PRC-5.2).
    Invalid,
    /// The operation is not for who asked (PRC-5.2).
    WrongCaller,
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
    /// The bundled provider runs: its folder is renewed only while it is stopped.
    ProviderRuns,
    /// The bundled provider did not answer from its new folder: the old one is in use again.
    ProviderSilent,
    /// This generated secret exists, and is never replaced (PRC-5.7).
    SecretExists,
    /// This file is damaged, missing or not from who it should (INS-1.3).
    Unverified(String),
    /// Nobody that is accepted signed this backup (BKP-5.1).
    Signature,
    /// Another row made this backup (BKP-5.3).
    OtherRow,
    /// The row may not be installed: it was withdrawn, or it is not for this system.
    RowRefused,
    /// This folder was already there and is not of the system (PRC-5.9).
    FolderTaken(PathBuf),
    /// The folder chosen cannot be used (PRC-5.2, operation 8), when it is so because of its disk.
    FolderRefused(Option<Unfit>),
    /// The folder chosen has none with backups (BKP-5.1).
    FolderWithoutBackups,
    /// This range is not a private one (NET-5.1).
    RangePublic(String),
    /// No address was prepared yet, so nothing has a name.
    NoAddress,
    /// The root is not that of this installation and nothing more (NET-2.3).
    RootRefused,
    /// Another line of the `hosts` file gives a name of the installation this address (NET-2.10).
    NameTaken(IpAddr),
    /// The system is older than the oldest reference one (INS-5.1).
    SystemVersion(OldSystem),
    /// Only so many bytes are free (INS-5.1).
    Space(u64),
    /// The program with this name, when it is known, holds this port (INS-5.1).
    PortInUse(u16, Option<String>),
    /// The issuing helper did not sign a leaf: this word of its answer says why.
    NotSigned(String),
    /// This certificate does not serve, for this first cause (NET-3.6, NET-3.9).
    Certificate(Invalid),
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

impl From<std::io::Error> for Refusal {
    fn from(error: std::io::Error) -> Self {
        Self::System(error.into())
    }
}

impl From<NotPlaced<Self>> for Refusal {
    fn from(not_placed: NotPlaced<Self>) -> Self {
        match not_placed {
            NotPlaced::Invalid(invalid) => Self::Certificate(invalid),
            NotPlaced::Folder(refusal) => refusal,
        }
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
            Self::WrongCaller => (Refused, "wrong-caller"),
            Self::NotInThisVersion => (Refused, "not-in-this-version"),
            Self::NotOnThisSystem => (Refused, "not-on-this-system"),
            Self::Unsettled => (Refused, "unsettled"),
            Self::NotInstalled => (Refused, "not-installed"),
            Self::AlreadyInstalled => (Refused, "already-installed"),
            Self::Unknown => (Refused, "unknown"),
            Self::ProviderRuns => (Refused, "provider-runs"),
            Self::ProviderSilent => (Failed, "provider-silent"),
            Self::SecretExists => (Refused, "secret-exists"),
            Self::Unverified(_) => (Refused, "unverified"),
            Self::Signature => (Refused, "signature"),
            Self::OtherRow => (Refused, "other-row"),
            Self::RowRefused => (Refused, "row-refused"),
            Self::FolderTaken(_) => (Refused, "folder-taken"),
            Self::FolderRefused(None) => (Refused, "folder-refused"),
            Self::FolderRefused(Some(Unfit::NoOwners)) => (Refused, "folder-no-owners"),
            Self::FolderRefused(Some(Unfit::Fat32)) => (Refused, "folder-fat32"),
            Self::FolderRefused(Some(Unfit::NotMountedAtStart)) => (Refused, "folder-not-mounted-at-start"),
            Self::FolderWithoutBackups => (Refused, "folder-without-backups"),
            Self::RangePublic(_) => (Refused, "range-public"),
            Self::NoAddress => (Refused, "no-address"),
            Self::RootRefused => (Refused, "root-refused"),
            Self::NameTaken(_) => (Refused, "name-taken"),
            Self::PortInUse(..) => (Refused, "port-in-use"),
            Self::SystemVersion(_) => (Refused, "system-version"),
            Self::Space(_) => (Refused, "space"),
            Self::NotSigned(_) => (Failed, "not-signed"),
            Self::Certificate(invalid) => (Refused, invalid.word()),
            Self::System(_) => (Failed, "system"),
            Self::Kept(_) => (Failed, "kept"),
            Self::Randomness => (Failed, "randomness"),
        }
    }

    /// The code of the registry, when it has one.
    pub const fn code(&self) -> Option<Code> {
        match self {
            Self::Unverified(_) => Some(Code::InstallUnverified),
            Self::Signature => Some(Code::BackupSignatureInvalid),
            Self::OtherRow => Some(Code::BackupRowUnknown),
            Self::FolderTaken(_) => Some(Code::InstallFolderTaken),
            Self::FolderRefused(_) => Some(Code::FolderRefused),
            Self::RangePublic(_) => Some(Code::RangePublic),
            Self::NameTaken(_) => Some(Code::NameTaken),
            Self::PortInUse(..) => Some(Code::PortInUse),
            Self::SystemVersion(_) => Some(Code::SystemVersion),
            Self::Space(_) => Some(Code::InstallSpace),
            Self::NotSigned(_) => Some(Code::RenewalFailed),
            Self::Certificate(_) => Some(Code::CertificateInvalid),
            _ => None,
        }
    }

    /// The answer that says it. It holds no path and no text of the message, but the address of the device or
    /// of the line that has a name.
    pub fn answer(&self) -> Answer {
        let (outcome, reason) = self.told();
        let mut answer = Answer::new(outcome, Some(reason), self.code().map(Code::as_str), Told::default());
        if let Self::NameTaken(address) = self {
            answer.address = Some(address.to_string());
        }
        answer
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // For whoever looks for the cause in the log: names of folders and of tools, never a secret.
        match self {
            Self::System(error) => write!(formatter, "{}, {error}", self.told().1),
            Self::Kept(error) => write!(formatter, "{}, {error}", self.told().1),
            Self::NotSigned(reason) => write!(formatter, "{}, {reason}", self.told().1),
            _ => formatter.write_str(self.told().1),
        }
    }
}

impl std::error::Error for Refusal {}

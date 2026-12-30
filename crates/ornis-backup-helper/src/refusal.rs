//! Why the helper did not do what was asked.

use crate::message::{Answer, Outcome};
use ornis_backup::{AUTHORITY, BackupError};
use ornis_durable::DocumentError;
use ornis_findings::Code;
use std::fmt;

/// Why the helper did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The message is none that the helper reads.
    Invalid,
    /// It is not of the list of this caller.
    WrongCaller,
    /// No row is installed, or what is known of it cannot be read.
    Row,
    /// The backup was made by this row, and another one is installed (BKP-5.3).
    OtherRow(String),
    /// The installed row has no such module, or it is not copied so.
    Unknown,
    /// The installation has no name yet: its address was never prepared.
    NoAddress,
    /// There is no recovery key, or no person confirmed it.
    NoRecoveryKey,
    /// A person confirmed the recovery key, and nobody allows another one (BKP-2.11).
    Confirmed,
    /// This task checked no backup.
    NotChecked,
    /// The issuing helper did not say which root there is.
    Authority,
    /// It answered that its own files are damaged.
    AuthorityLost,
    /// The updater did not record a signing key, which signs nothing until it does.
    Unrecorded,
    /// What the helper keeps could not be read or written.
    Kept(DocumentError),
    /// The backup could not be made, or is not right.
    Backup(BackupError),
    /// The exchange folder of this module, or of the provider, could not be emptied or filled.
    Exchange(String, BackupError),
}

impl From<DocumentError> for Refusal {
    fn from(error: DocumentError) -> Self {
        Self::Kept(error)
    }
}

impl From<BackupError> for Refusal {
    fn from(error: BackupError) -> Self {
        Self::Backup(error)
    }
}

impl Refusal {
    /// How the request ended, the word for it, and its code.
    const fn told(&self) -> (Outcome, &'static str, Option<Code>) {
        use Outcome::{Failed, Refused};
        const INCOMPLETE: Option<Code> = Some(Code::BackupIncomplete);
        match self {
            Self::Invalid => (Refused, "invalid", None),
            Self::WrongCaller => (Refused, "wrong-caller", None),
            Self::Row => (Refused, "row", None),
            Self::OtherRow(_) => (Refused, "other-row", Some(Code::BackupRowUnknown)),
            Self::Unknown => (Refused, "unknown", None),
            Self::NoAddress => (Refused, "no-address", None),
            Self::NoRecoveryKey => (Refused, "no-recovery-key", None),
            Self::Confirmed => (Refused, "confirmed", None),
            Self::NotChecked => (Refused, "not-checked", None),
            Self::Authority | Self::AuthorityLost => (Failed, "authority", INCOMPLETE),
            Self::Unrecorded => (Failed, "unrecorded", INCOMPLETE),
            Self::Kept(_) => (Failed, "kept", None),
            Self::Exchange(..) => (Failed, "system", INCOMPLETE),
            Self::Backup(error) => match error {
                BackupError::Name(_) => (Failed, "name", INCOMPLETE),
                BackupError::Content(_) | BackupError::Files(_) => (Failed, "content", INCOMPLETE),
                BackupError::Checksum(_) => (Failed, "checksum", INCOMPLETE),
                BackupError::Format => (Failed, "format", INCOMPLETE),
                BackupError::Recipient => (Refused, "recipient", INCOMPLETE),
                BackupError::Key => (Refused, "key", Some(Code::BackupKeyWrong)),
                BackupError::Signature => (Refused, "signature", Some(Code::BackupSignatureInvalid)),
                BackupError::System(_) => (Failed, "system", None),
            },
        }
    }

    /// The answer that says it.
    pub fn answer(&self) -> Answer {
        let (outcome, reason, code) = self.told();
        let item = match self {
            Self::Exchange(item, _)
            | Self::OtherRow(item)
            | Self::Backup(
                BackupError::Name(item)
                | BackupError::Content(item)
                | BackupError::Files(item)
                | BackupError::Checksum(item),
            ) => Some(item.clone()),
            Self::AuthorityLost => Some(AUTHORITY.to_owned()),
            _ => None,
        };
        Answer {
            reason: Some(reason),
            code: code.map(Code::as_str),
            item,
            ..Answer::new(outcome)
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // For whoever looks for the cause in the log: the name of a file, never what is in it.
        match self {
            Self::Kept(error) => write!(formatter, "kept, {error}"),
            Self::Exchange(module, error) => write!(formatter, "exchange of {module}, {error}"),
            Self::Backup(error) => write!(formatter, "{}, {error}", self.told().1),
            _ => formatter.write_str(self.told().1),
        }
    }
}

impl std::error::Error for Refusal {}

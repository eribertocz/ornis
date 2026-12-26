//! Why a backup was not made or not opened.

use std::fmt;
use std::io::ErrorKind;

/// Why a backup was not made or not opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackupError {
    /// This file cannot exist on every platform (BKP-2.7).
    Name(String),
    /// This file could not be read whole, or changed while it was read.
    Content(String),
    /// This part has more files than a manifest may name (BKP-2.10).
    Files(String),
    /// The checksum, the size or the place of this file is not the one of the manifest (BKP-1.6).
    Checksum(String),
    /// The file is no backup of this format, or was cut.
    Format,
    /// The backup is encrypted also to a recipient of another kind (BKP-2.2).
    Recipient,
    /// The key does not open it (BKP-5.1).
    Key,
    /// The manifest is not signed by the key that is expected (BKP-5.1).
    Signature,
    /// The system failed: what is written or read stopped.
    System(ErrorKind),
}

impl From<std::io::Error> for BackupError {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            // The end of the file came too soon, or a piece of it is not what was encrypted.
            ErrorKind::UnexpectedEof | ErrorKind::InvalidData => Self::Format,
            kind => Self::System(kind),
        }
    }
}

impl fmt::Display for BackupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(path) => write!(formatter, "the name cannot exist on every platform: {path:?}"),
            Self::Content(path) => write!(formatter, "the file changed or could not be read: {path:?}"),
            Self::Files(part) => write!(formatter, "more files than a backup takes: {part:?}"),
            Self::Checksum(path) => write!(formatter, "the file is not the one of the manifest: {path:?}"),
            Self::Format => formatter.write_str("not a whole backup of this format"),
            Self::Recipient => formatter.write_str("encrypted to a recipient of another kind"),
            Self::Key => formatter.write_str("the key does not open the backup"),
            Self::Signature => formatter.write_str("the manifest is not signed by the expected key"),
            Self::System(kind) => write!(formatter, "the system failed: {kind}"),
        }
    }
}

impl std::error::Error for BackupError {}

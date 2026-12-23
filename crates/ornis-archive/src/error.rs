//! Why an archive was refused.

use crate::limits::Limit;
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use std::io;

/// Why reading an archive stopped.
#[derive(Debug)]
pub enum ArchiveError {
    /// The archive passes a limit of DLV-14.11.
    Limit(Limit),
    /// An entry has an absolute path, a `..` or, except in a layer of an image (DLV-3.7), a link
    /// that points outside the archive (DLV-3.5). It holds the path of the entry, as the archive writes it.
    Unsafe(String),
    /// The archive is not of the one form that every reader understands alike (DLV-3.9 to DLV-3.11).
    Ambiguous,
    /// The archive is not one of its format, or reading it failed.
    Unreadable(io::Error),
}

impl ArchiveError {
    /// The finding of the refusal for the archive file: `ORN_DLV_ARCHIVE_LIMIT` (DLV-14.11) or
    /// `ORN_DLV_ARCHIVE_UNSAFE` (DLV-3.5), also for another form (DLV-3.9 to DLV-3.11). An archive that could not be read has no finding of
    /// its own: the caller decides what it means.
    pub fn finding(&self, archive: &ReleaseFileName) -> Option<Finding> {
        match self {
            Self::Limit(_) => Some(Finding::new(Code::ArchiveLimit, Rule::DLV_14_11, archive.clone())),
            Self::Unsafe(_) | Self::Ambiguous => {
                Some(Finding::new(Code::ArchiveUnsafe, Rule::DLV_3_5, archive.clone()))
            }
            Self::Unreadable(_) => None,
        }
    }
}

impl From<Limit> for ArchiveError {
    fn from(limit: Limit) -> Self {
        Self::Limit(limit)
    }
}

impl From<io::Error> for ArchiveError {
    fn from(error: io::Error) -> Self {
        Self::Unreadable(error)
    }
}

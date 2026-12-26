//! Why the files of a row were not verified.

use std::fmt;
use std::io::ErrorKind;

/// Why the files of a row were not verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotVerified<E> {
    /// This file is damaged, missing or not from who it should (INS-1.3).
    File(String),
    /// The row may not be installed: it was withdrawn, it is not for this system, or it does not say which files are
    /// its own.
    Row,
    /// A copy could not be read.
    Disk(ErrorKind),
    /// A file could not be copied.
    Copy(E),
}

impl<E: fmt::Display> fmt::Display for NotVerified<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(name) => write!(formatter, "the file {name} is not verified"),
            Self::Row => formatter.write_str("the row may not be installed"),
            Self::Disk(kind) => write!(formatter, "a copy cannot be read: {kind}"),
            Self::Copy(error) => error.fmt(formatter),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for NotVerified<E> {}

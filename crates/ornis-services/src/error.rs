//! Why a door of the system did not do what was asked.

use std::fmt;
use std::io::ErrorKind;
use std::path::PathBuf;

/// A failure of the service manager, of a folder or of a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemError {
    /// This folder was already there and is not of the system (PRC-5.9).
    Taken(PathBuf),
    /// An account of this name was already there and is not one of a service.
    Account(String),
    /// A tool of the system ended with a failure: the tool.
    Tool(&'static str),
    /// The service does not exist.
    Unknown,
    /// Any other failure of the system, with its number when the system gave one: many have no kind of their own.
    Failed(ErrorKind, Option<i32>),
}

impl From<std::io::Error> for SystemError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.kind(), error.raw_os_error())
    }
}

impl fmt::Display for SystemError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Taken(folder) => write!(formatter, "the folder {} is not of the system", folder.display()),
            Self::Account(name) => write!(formatter, "the account {name} is not that of a service"),
            Self::Tool(tool) => write!(formatter, "{tool} failed"),
            Self::Unknown => formatter.write_str("the service does not exist"),
            Self::Failed(kind, None) => write!(formatter, "the system failed: {kind}"),
            Self::Failed(kind, Some(number)) => write!(formatter, "the system failed: {kind}, {number}"),
        }
    }
}

impl std::error::Error for SystemError {}

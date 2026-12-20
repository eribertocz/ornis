//! Why a fixture release could not be built.

use std::fmt;

/// Why a fixture release could not be built: always a mistake of the test that asked for it.
#[derive(Debug)]
pub enum FixtureError {
    /// Writing an archive failed.
    Io(std::io::Error),
    /// Writing a zip archive failed.
    Zip(zip::result::ZipError),
    /// A published example or a JSON value could not be read or written.
    Json(serde_json::Error),
    /// A JSON Pointer of a change of the sheet names no place of the sheet.
    Pointer(String),
    /// A path of an archive entry does not fit the 100 bytes of a tar header.
    EntryPath(String),
}

impl fmt::Display for FixtureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "writing an archive failed: {error}"),
            Self::Zip(error) => write!(formatter, "writing a zip archive failed: {error}"),
            Self::Json(error) => write!(formatter, "a JSON value failed: {error}"),
            Self::Pointer(pointer) => write!(formatter, "no place of the sheet at {pointer}"),
            Self::EntryPath(path) => write!(formatter, "an entry path longer than 100 bytes: {path}"),
        }
    }
}

impl std::error::Error for FixtureError {}

impl From<std::io::Error> for FixtureError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<zip::result::ZipError> for FixtureError {
    fn from(error: zip::result::ZipError) -> Self {
        Self::Zip(error)
    }
}

impl From<serde_json::Error> for FixtureError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

//! Files that are replaced whole: after a cut at any byte the file is the old one or the new one.

use crate::disk::{Disk, DiskError, FileName};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt;

/// Replace the file `name` with `bytes` in one step, durable when it returns. When it fails, the
/// file is still the old one, or already the new one if only its confirmation failed.
pub fn replace(disk: &dyn Disk, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
    let unfinished = name.unfinished();
    let written = disk
        .write(&unfinished, bytes)
        .and_then(|()| disk.rename(&unfinished, name));
    if written.is_err() {
        // The room of the unfinished copy is given back; the next replacement writes over a rest.
        let _removed = disk.remove(&unfinished);
    }
    written
}

/// Why a JSON document could not be read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentError {
    /// The disk failed.
    Disk(DiskError),
    /// The file is not a document of a version this program knows.
    Format,
}

impl From<DiskError> for DocumentError {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disk(error) => error.fmt(formatter),
            Self::Format => formatter.write_str("the document is not of a known version"),
        }
    }
}

impl std::error::Error for DocumentError {}

/// Replace the file `name` with `document` as one line of JSON.
pub fn replace_document<T: Serialize>(disk: &dyn Disk, name: &FileName, document: &T) -> Result<(), DocumentError> {
    let mut bytes = serde_json::to_vec(document).map_err(|_| DocumentError::Format)?;
    bytes.push(b'\n');
    Ok(replace(disk, name, &bytes)?)
}

/// The JSON document of the file `name`, or `None` when the file does not exist.
pub fn read_document<T: DeserializeOwned>(disk: &dyn Disk, name: &FileName) -> Result<Option<T>, DocumentError> {
    let Some(bytes) = disk.read(name)? else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| DocumentError::Format)
}

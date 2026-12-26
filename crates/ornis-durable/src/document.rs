//! Files that are replaced whole: after a cut at any byte the file is the old one or the new one.

use crate::disk::{Disk, DiskError, FileName};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt;
use std::io::{Read, Write};
use zeroize::Zeroizing;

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

/// The most bytes that are read at once.
const STEP: usize = 4096;

/// Bytes that may hold a secret. When they need more memory, that of before is overwritten, and so is the last one when it
/// is dropped: they are nowhere else.
#[derive(Default)]
pub struct Wiped(Zeroizing<Vec<u8>>);

impl Wiped {
    /// `document` as one line of JSON, without its end.
    pub fn json<T: Serialize>(document: &T) -> Result<Self, DocumentError> {
        let mut bytes = Self::default();
        serde_json::to_writer(&mut bytes, document).map_err(|_| DocumentError::Format)?;
        Ok(bytes)
    }

    /// Everything of `content`.
    fn read(mut content: impl Read) -> Result<Self, DiskError> {
        let (mut bytes, mut step) = (Self::default(), Zeroizing::new([0; STEP]));
        loop {
            match content.read(step.as_mut())? {
                0 => return Ok(bytes),
                read => bytes.add(step.get(..read).unwrap_or_default()),
            }
        }
    }

    fn add(&mut self, more: &[u8]) {
        let needed = self.0.len() + more.len();
        if needed > self.0.capacity() {
            let mut larger = Zeroizing::new(Vec::with_capacity(needed.max(2 * self.0.capacity()).max(STEP)));
            larger.extend_from_slice(&self.0);
            self.0 = larger;
        }
        self.0.extend_from_slice(more);
    }

    /// The bytes, for who overwrites them after their use.
    pub fn take(mut self) -> Vec<u8> {
        std::mem::take(&mut *self.0)
    }
}

impl AsRef<[u8]> for Wiped {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Write for Wiped {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.add(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Replace the file `name` with `document` as one line of JSON. The memory where it was written is overwritten.
pub fn replace_document<T: Serialize>(disk: &dyn Disk, name: &FileName, document: &T) -> Result<(), DocumentError> {
    let mut bytes = Wiped::json(document)?;
    bytes.add(b"\n");
    Ok(replace(disk, name, bytes.as_ref())?)
}

/// The JSON document of the file `name`, or `None` when the file does not exist. The memory where it was read is
/// overwritten.
pub fn read_document<T: DeserializeOwned>(disk: &dyn Disk, name: &FileName) -> Result<Option<T>, DocumentError> {
    let Some(content) = disk.reader(name)? else {
        return Ok(None);
    };
    let bytes = Wiped::read(content)?;
    serde_json::from_slice(bytes.as_ref())
        .map(Some)
        .map_err(|_| DocumentError::Format)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pri_6_bytes_that_may_hold_a_secret_are_whole_however_they_come() {
        let content: Vec<u8> = (0..20_000u32).map(|number| number.to_le_bytes()[0]).collect();
        let read = Wiped::read(&content[..]).map(Wiped::take);
        assert_eq!(read, Ok(content.clone()));
        let mut written = Wiped::default();
        assert!(
            content
                .chunks(7)
                .all(|piece| written.write(piece).is_ok_and(|length| length == piece.len()))
        );
        assert_eq!(written.as_ref(), content);
    }
}

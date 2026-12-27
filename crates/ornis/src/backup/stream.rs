//! The two directions of the stream of a backup: from the helper to its file, and from its file to the helper.

use super::volumes::Unfinished;
use ornis_backup::FileDigest;
use ornis_durable::DiskError;
use ornis_local_call::{MESSAGE_LIMIT, Pieces};
use std::io::{ErrorKind, Read};

/// What the helper gives goes to a file.
pub(super) struct Writing {
    file: Box<dyn Unfinished>,
    digest: FileDigest,
    bytes: u64,
    /// The empty piece came: nothing was cut (ARC-1.3).
    is_over: bool,
    failed: Option<DiskError>,
}

impl Writing {
    pub fn new(file: Box<dyn Unfinished>) -> Self {
        Self {
            file,
            digest: FileDigest::default(),
            bytes: 0,
            is_over: false,
            failed: None,
        }
    }

    /// The size and the checksum of the whole file, on the disk; the failure of the disk, or none when it was cut.
    pub fn end(self) -> Result<(u64, String), Option<DiskError>> {
        if let Some(failed) = self.failed {
            return Err(Some(failed));
        }
        if !self.is_over {
            return Err(None);
        }
        self.file.finish().map_err(Some)?;
        let digest = self.digest.end().map_err(|_| None)?;
        Ok((self.bytes, digest.to_hex()))
    }
}

impl Pieces for Writing {
    fn take(&mut self, piece: &[u8]) -> std::io::Result<()> {
        if self.is_over {
            return Err(ErrorKind::InvalidData.into());
        }
        self.is_over = piece.is_empty();
        let written = self.file.write_all(piece);
        self.failed = written.as_ref().err().map(|error| error.kind().into());
        self.digest.take(piece);
        self.bytes += piece.len() as u64;
        written
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        Err(ErrorKind::InvalidData.into())
    }
}

/// What is read of a file goes to the helper.
pub(super) struct Reading(Box<dyn Read + Send>);

impl Reading {
    pub fn new(file: Box<dyn Read + Send>) -> Self {
        Self(file)
    }
}

impl Pieces for Reading {
    fn take(&mut self, _: &[u8]) -> std::io::Result<()> {
        Err(ErrorKind::InvalidData.into())
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        let mut piece = Vec::with_capacity(MESSAGE_LIMIT);
        (&mut self.0).take(MESSAGE_LIMIT as u64).read_to_end(&mut piece)?;
        Ok(piece)
    }
}

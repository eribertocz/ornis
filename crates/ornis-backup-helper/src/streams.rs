//! The stream of a call as something to write to and to read from.

use ornis_backup::{BackupError, MANIFEST_LIMIT, copy_wiped};
use ornis_local_call::{MESSAGE_LIMIT, Stream};
use std::io::{Read, Write};

/// What is written to it goes to the caller, in pieces.
pub(crate) struct Sending<'stream> {
    stream: &'stream mut dyn Stream,
    piece: Vec<u8>,
}

impl<'stream> Sending<'stream> {
    pub fn new(stream: &'stream mut dyn Stream) -> Self {
        Self {
            stream,
            piece: Vec::with_capacity(MESSAGE_LIMIT),
        }
    }
}

impl Sending<'_> {
    /// Give the last piece, and the empty one that says that nothing was cut (ARC-1.3).
    pub fn end(mut self) -> std::io::Result<()> {
        self.flush()?;
        self.stream.send(&[])
    }
}

impl Write for Sending<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.piece.len() == MESSAGE_LIMIT {
            self.flush()?;
        }
        let taken = bytes.len().min(MESSAGE_LIMIT - self.piece.len());
        self.piece.extend_from_slice(bytes.get(..taken).unwrap_or_default());
        Ok(taken)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.piece.is_empty() {
            self.stream.send(&self.piece)?;
            self.piece.clear();
        }
        Ok(())
    }
}

/// What the caller gives is read from it, up to its end.
pub(crate) struct Receiving<'stream> {
    stream: &'stream mut dyn Stream,
    piece: std::io::Cursor<Vec<u8>>,
    is_over: bool,
}

impl<'stream> Receiving<'stream> {
    pub fn new(stream: &'stream mut dyn Stream) -> Self {
        Self {
            stream,
            piece: std::io::Cursor::default(),
            is_over: false,
        }
    }
}

impl Receiving<'_> {
    /// Read what is left, up to the empty piece that says that nothing was cut (ARC-1.3): without it nothing of the stream
    /// is used. After the files only the manifest and its signature may come.
    pub fn end(&mut self) -> Result<(), BackupError> {
        let most = 2 * MANIFEST_LIMIT;
        copy_wiped(&mut self.take(most), &mut std::io::sink())?;
        self.is_over.then_some(()).ok_or(BackupError::Format)
    }
}

impl Read for Receiving<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        if !self.is_over && self.piece.position() == self.piece.get_ref().len() as u64 {
            self.piece = std::io::Cursor::new(self.stream.receive()?);
            self.is_over = self.piece.get_ref().is_empty();
        }
        self.piece.read(bytes)
    }
}

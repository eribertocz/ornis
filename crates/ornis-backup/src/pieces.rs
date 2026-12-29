//! A large content that travels in pieces, as something to write to and to read from. Whoever gives it ends it with an empty
//! piece: without that one, it was cut.

use crate::error::BackupError;
use crate::limit::MANIFEST_LIMIT;
use crate::writing::copy_wiped;
use std::io::{Cursor, Read, Write};

/// What is written to it goes on in pieces of a size.
pub struct Sending<Send> {
    send: Send,
    limit: usize,
    piece: Vec<u8>,
}

impl<Send: FnMut(&[u8]) -> std::io::Result<()>> Sending<Send> {
    /// Give each piece, of at most `limit` bytes, to `send`.
    pub fn new(limit: usize, send: Send) -> Self {
        Self {
            send,
            limit,
            piece: Vec::with_capacity(limit),
        }
    }

    /// Give the last piece, and the empty one that says that nothing was cut.
    pub fn end(mut self) -> std::io::Result<()> {
        self.flush()?;
        (self.send)(&[])
    }
}

impl<Send: FnMut(&[u8]) -> std::io::Result<()>> Write for Sending<Send> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.piece.len() == self.limit {
            self.flush()?;
        }
        let taken = bytes.len().min(self.limit - self.piece.len());
        self.piece.extend_from_slice(bytes.get(..taken).unwrap_or_default());
        Ok(taken)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.piece.is_empty() {
            (self.send)(&self.piece)?;
            self.piece.clear();
        }
        Ok(())
    }
}

/// What comes in pieces is read from it, up to its end.
pub struct Receiving<Receive> {
    receive: Receive,
    piece: Cursor<Vec<u8>>,
    is_over: bool,
}

impl<Receive: FnMut() -> std::io::Result<Vec<u8>>> Receiving<Receive> {
    /// Read the pieces that `receive` gives.
    pub fn new(receive: Receive) -> Self {
        Self {
            receive,
            piece: Cursor::default(),
            is_over: false,
        }
    }

    /// Read what is left, up to the empty piece that says that nothing was cut: without it nothing of the content is used.
    /// After the files of a backup only its manifest and the signature may come.
    pub fn end(&mut self) -> Result<(), BackupError> {
        let most = 2 * MANIFEST_LIMIT;
        copy_wiped(&mut self.take(most), &mut std::io::sink())?;
        self.is_over.then_some(()).ok_or(BackupError::Format)
    }
}

impl<Receive: FnMut() -> std::io::Result<Vec<u8>>> Read for Receiving<Receive> {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        if !self.is_over && self.piece.position() == self.piece.get_ref().len() as u64 {
            self.piece = Cursor::new((self.receive)()?);
            self.is_over = self.piece.get_ref().is_empty();
        }
        self.piece.read(bytes)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, reason = "a test: a failed expectation is a failed test")]

    use super::*;

    #[test]
    fn bkp_1_6_what_is_sent_in_pieces_is_received_whole_and_one_that_was_cut_is_not() {
        let content: Vec<u8> = (0..=255).cycle().take(1000).collect();
        let mut pieces = Vec::new();
        let mut sending = Sending::new(300, |piece: &[u8]| {
            pieces.push(piece.to_vec());
            Ok(())
        });
        sending.write_all(&content).expect("sent");
        sending.end().expect("sent");
        let sizes: Vec<usize> = pieces.iter().map(Vec::len).collect();
        assert_eq!(sizes, [300, 300, 300, 100, 0]);
        for is_cut in [false, true] {
            let mut given = pieces.clone().into_iter().take(if is_cut { 4 } else { 5 });
            let mut receiving = Receiving::new(|| given.next().ok_or(std::io::ErrorKind::UnexpectedEof.into()));
            let mut read = vec![0; 1000];
            receiving.read_exact(&mut read).expect("read");
            assert_eq!(read, content);
            assert_eq!(receiving.end().is_ok(), !is_cut);
        }
    }
}

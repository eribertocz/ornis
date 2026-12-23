//! A deflated stream, read up to the end that the stream itself says.

use flate2::{Decompress, FlushDecompress, Status};
use std::io::{self, BufRead, Read};

/// The content of a deflated stream. A stream that stops before its end is an error, and what
/// follows its end stays in the source.
pub(crate) struct Inflated<R> {
    source: R,
    state: Decompress,
    has_ended: bool,
}

impl<R> Inflated<R> {
    pub(crate) fn new(source: R) -> Self {
        Self {
            source,
            state: Decompress::new(false),
            has_ended: false,
        }
    }

    /// The source, just after the end of the stream once it has been read.
    pub(crate) fn source(&mut self) -> &mut R {
        &mut self.source
    }
}

/// How far a count went.
fn since(before: u64, after: u64) -> usize {
    usize::try_from(after.saturating_sub(before)).unwrap_or(usize::MAX)
}

impl<R: BufRead> Read for Inflated<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while !self.has_ended && !buffer.is_empty() {
            let input = self.source.fill_buf()?;
            let is_last = input.is_empty();
            let (taken, given) = (self.state.total_in(), self.state.total_out());
            let status = self
                .state
                .decompress(input, buffer, FlushDecompress::None)
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
            let taken = since(taken, self.state.total_in());
            let given = since(given, self.state.total_out());
            self.source.consume(taken);
            self.has_ended = status == Status::StreamEnd;
            if given > 0 {
                return Ok(given);
            }
            if is_last && !self.has_ended {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            if taken == 0 && !self.has_ended {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        Ok(0)
    }
}

//! Readers that count what passes through them, so that a compressed stream is refused as soon
//! as it passes the compression ratio (DLV-14.11), before more is read.

use crate::error::ArchiveError;
use crate::limits::Limit;
use std::cell::Cell;
use std::io::{self, Read};
use std::rc::Rc;

/// A count of bytes shared between two readers of one stream.
#[derive(Clone, Debug, Default)]
pub(crate) struct Meter(Rc<Cell<u64>>);

impl Meter {
    pub(crate) fn add(&self, bytes: usize) {
        self.0
            .set(self.0.get().saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX)));
    }

    pub(crate) fn get(&self) -> u64 {
        self.0.get()
    }
}

/// Why a reader stopped a stream that is not broken.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Stop {
    /// It passes a limit.
    Limit(Limit),
    /// It is not of the one form accepted.
    AnotherForm,
}

/// Why a reader stopped, kept so that the error of the archive reader that called it can be
/// told apart from a broken stream.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tripwire(Rc<Cell<Option<Stop>>>);

impl Tripwire {
    /// Keeps why the reader stops, and gives the error it stops with.
    pub(crate) fn trip(&self, stop: Stop) -> io::Error {
        self.0.set(Some(stop));
        io::Error::from(io::ErrorKind::InvalidData)
    }

    /// The reason that stopped the stream, when there is one, in the place of the error it caused.
    pub(crate) fn settle<T>(&self, read: Result<T, ArchiveError>) -> Result<T, ArchiveError> {
        read.map_err(|error| match self.0.get() {
            Some(Stop::Limit(limit)) => ArchiveError::Limit(limit),
            Some(Stop::AnotherForm) => ArchiveError::Ambiguous,
            None => error,
        })
    }
}

/// A reader that counts the bytes it gives.
pub(crate) struct Counted<R> {
    inner: R,
    meter: Meter,
}

impl<R> Counted<R> {
    pub(crate) fn new(inner: R, meter: Meter) -> Self {
        Self { inner, meter }
    }
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.meter.add(read);
        Ok(read)
    }
}

/// The decompressed side of a stream: it fails as soon as the bytes it gave pass the ratio to
/// the compressed bytes read so far.
pub(crate) struct RatioGuard<R> {
    inner: R,
    compressed: Meter,
    decompressed: u64,
    ratio: u64,
    tripwire: Tripwire,
}

impl<R> RatioGuard<R> {
    pub(crate) fn new(inner: R, compressed: Meter, ratio: u64, tripwire: Tripwire) -> Self {
        Self {
            inner,
            compressed,
            decompressed: 0,
            ratio,
            tripwire,
        }
    }
}

impl<R: Read> Read for RatioGuard<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.decompressed = self
            .decompressed
            .saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        if self.decompressed > self.compressed.get().saturating_mul(self.ratio) {
            return Err(self.tripwire.trip(Stop::Limit(Limit::CompressionRatio)));
        }
        Ok(read)
    }
}

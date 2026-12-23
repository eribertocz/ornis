//! Readers that count what passes through them, so that a compressed stream is refused as soon
//! as it passes the compression ratio (DLV-14.11), before more is read.

use crate::limits::Limit;
use std::cell::Cell;
use std::io::{self, Read};
use std::rc::Rc;

/// A count of bytes shared between two readers of one stream.
#[derive(Clone, Debug, Default)]
pub(crate) struct Meter(Rc<Cell<u64>>);

impl Meter {
    fn add(&self, bytes: usize) {
        self.0
            .set(self.0.get().saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX)));
    }

    fn get(&self) -> u64 {
        self.0.get()
    }
}

/// The limit a reader passed, kept so that the error of the archive reader that called it can be
/// told apart from a broken stream.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tripwire(Rc<Cell<Option<Limit>>>);

impl Tripwire {
    pub(crate) fn trip(&self, limit: Limit) -> io::Error {
        self.0.set(Some(limit));
        io::Error::from(io::ErrorKind::FileTooLarge)
    }

    /// The limit that was passed, if any.
    pub(crate) fn tripped(&self) -> Option<Limit> {
        self.0.get()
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
            return Err(self.tripwire.trip(Limit::CompressionRatio));
        }
        Ok(read)
    }
}

/// A reader that fails as soon as it gives more bytes than a total.
pub(crate) struct Capped<R> {
    inner: R,
    remaining: u64,
    tripwire: Tripwire,
}

impl<R> Capped<R> {
    pub(crate) fn new(inner: R, total: u64, tripwire: Tripwire) -> Self {
        Self {
            inner,
            remaining: total,
            tripwire,
        }
    }
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        let counted = u64::try_from(read).unwrap_or(u64::MAX);
        self.remaining = self
            .remaining
            .checked_sub(counted)
            .ok_or_else(|| self.tripwire.trip(Limit::TotalSize))?;
        Ok(read)
    }
}

/// The content of an entry, which may not give more bytes than the entry declares.
pub(crate) struct Declared<R> {
    inner: R,
    remaining: u64,
}

impl<R> Declared<R> {
    pub(crate) fn new(inner: R, size: u64) -> Self {
        Self { inner, remaining: size }
    }
}

impl<R: Read> Read for Declared<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        let counted = u64::try_from(read).unwrap_or(u64::MAX);
        self.remaining = self
            .remaining
            .checked_sub(counted)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
        Ok(read)
    }
}

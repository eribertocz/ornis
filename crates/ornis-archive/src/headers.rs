//! The extended headers of a tar archive, which hold the long path and the long target of the
//! entry that follows them, refused by the length they declare (DLV-14.11): the tar reader keeps
//! the whole text of an extended header in memory before it gives the entry.

use crate::counting::Tripwire;
use crate::limits::{Limit, Limits};
use std::cell::Cell;
use std::io::{self, Read};
use std::rc::Rc;

/// The size of a header, and what the content of an entry is padded to.
const BLOCK: u64 = 512;
const BLOCK_BYTES: usize = 512;
/// The largest extended header of the POSIX form (`x`), which holds the path, the target and any
/// other attribute: 1 MiB, the largest that the engines of the container images read.
const LARGEST_POSIX_HEADER: u64 = 1024 * 1024;

/// Where the next header of the archive starts, told by the reader of the entries, which knows
/// the size of the content between two headers.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeaderPosition {
    read: Rc<Cell<u64>>,
    next: Rc<Cell<Option<u64>>>,
}

impl HeaderPosition {
    /// The next header comes after a content of this size, which starts where the archive is
    /// read up to now.
    pub(crate) fn after(&self, content: u64) {
        self.next.set(after_content(self.read.get(), content));
    }
}

/// The position after a content and its padding.
fn after_content(start: u64, content: u64) -> Option<u64> {
    start.checked_add(content.checked_next_multiple_of(BLOCK)?)
}

/// A reader of a tar archive that refuses an extended header longer than the limits.
pub(crate) struct HeaderGuard<R> {
    inner: R,
    limits: Limits,
    position: HeaderPosition,
    header: Vec<u8>,
    tripwire: Tripwire,
}

impl HeaderGuard<()> {
    /// The size of the largest tar archive that the limits allow: its content and, for each
    /// entry, its padding, its header and its extended headers with theirs.
    pub(crate) fn largest_archive(limits: Limits) -> u64 {
        let of_an_entry = LARGEST_POSIX_HEADER
            .saturating_add(limits.path_bytes())
            .saturating_add(limits.link_bytes())
            .saturating_add(BLOCK.saturating_mul(8));
        limits
            .entries()
            .saturating_mul(of_an_entry)
            .saturating_add(limits.total_size())
    }
}

impl<R> HeaderGuard<R> {
    pub(crate) fn new(inner: R, limits: Limits, position: HeaderPosition, tripwire: Tripwire) -> Self {
        position.next.set(Some(0));
        Self {
            inner,
            limits,
            position,
            header: Vec::with_capacity(BLOCK_BYTES),
            tripwire,
        }
    }

    /// Takes the part of the next header that these bytes hold, the first of them at `start`.
    fn watch(&mut self, mut start: u64, mut bytes: &[u8]) -> io::Result<()> {
        while let Some(next) = self.position.next.get() {
            let wanted = next.saturating_add(u64::try_from(self.header.len()).unwrap_or(u64::MAX));
            let skipped = usize::try_from(wanted.saturating_sub(start)).unwrap_or(usize::MAX);
            let Some(rest) = bytes.get(skipped..).filter(|rest| !rest.is_empty()) else {
                return Ok(());
            };
            let missing = BLOCK_BYTES.saturating_sub(self.header.len());
            let (taken, left) = rest.split_at(missing.min(rest.len()));
            self.header.extend_from_slice(taken);
            start = wanted.saturating_add(u64::try_from(taken.len()).unwrap_or(u64::MAX));
            bytes = left;
            if self.header.len() == BLOCK_BYTES {
                self.position.next.set(self.after_header(start)?);
                self.header.clear();
            }
        }
        Ok(())
    }

    /// The position of the header after the extended header just read, whose content starts at
    /// `start`; `None` after the header of an entry, or at the end of the archive.
    fn after_header(&self, start: u64) -> io::Result<Option<u64>> {
        let header = tar::Header::from_byte_slice(&self.header);
        if header.as_ustar().is_none() && header.as_gnu().is_none() {
            return Ok(None);
        }
        let kind = header.entry_type();
        // The text of a GNU extended header ends with a NUL.
        let (limit, longest) = if kind.is_gnu_longname() {
            (Limit::PathLength, self.limits.path_bytes().saturating_add(1))
        } else if kind.is_gnu_longlink() {
            (Limit::LinkLength, self.limits.link_bytes().saturating_add(1))
        } else if kind.is_pax_local_extensions() {
            (Limit::LinkLength, LARGEST_POSIX_HEADER)
        } else {
            return Ok(None);
        };
        // A size that cannot be read is reported by the reader of the entries.
        let Ok(size) = header.entry_size() else {
            return Ok(None);
        };
        if size > longest {
            return Err(self.tripwire.trip(limit));
        }
        Ok(after_content(start, size))
    }
}

impl<R: Read> Read for HeaderGuard<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        let start = self.position.read.get();
        let bytes = u64::try_from(read).unwrap_or(u64::MAX);
        self.position.read.set(start.saturating_add(bytes));
        self.watch(start, buffer.get(..read).unwrap_or_default())?;
        Ok(read)
    }
}

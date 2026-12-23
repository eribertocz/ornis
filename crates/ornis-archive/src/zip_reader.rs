//! Zip archives (DLV-3.2), whose number of entries is read from the end of the archive before
//! the central directory is read, and whose form is checked before any entry (DLV-3.10). Every
//! entry is read to its end, with its size and its checksum (DLV-3.11).

use crate::Visit;
use crate::counting::{Stop, Tripwire};
use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;
use crate::inflate::Inflated;
use crate::limits::{Limit, Limits, Tally};
use crate::names;
use crate::one_path;
use crate::path::{self, Links};
use crate::zip_directory::directory;
use crate::zip_form::{self, Kind, Listed, Method};
use flate2::CrcReader;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Take};

/// Reads a zip archive entry by entry, within the limits, and gives every entry it accepts to
/// the visitor. It returns the entries, in the order of the central directory.
pub fn read_zip(mut reader: impl Read + Seek, limits: Limits, visit: Visit<'_>) -> Result<Vec<Entry>, ArchiveError> {
    let mut tally = Tally::new(limits);
    let directory = directory(&mut reader)?;
    tally.admit_count(directory.entries)?;
    let mut listing = Vec::new();
    for listed in zip_form::check(&mut reader, directory, limits)? {
        tally.admit(&listed.name, listed.uncompressed)?;
        tally.admit_ratio(listed.uncompressed, listed.compressed)?;
        reader.seek(SeekFrom::Start(listed.content))?;
        let tripwire = Tripwire::default();
        let mut content = Content::new(BufReader::new(&mut reader), &listed, tripwire.clone());
        let read = read_entry(&listed, &mut content, limits, visit);
        listing.push(tripwire.settle(read)?);
    }
    one_path::check(&listing)?;
    Ok(listing)
}

/// Gives an entry to the visitor and reads what it leaves of its content.
fn read_entry(
    listed: &Listed,
    content: &mut Content<impl BufRead>,
    limits: Limits,
    visit: Visit<'_>,
) -> Result<Entry, ArchiveError> {
    let entry = match listed.kind {
        Kind::File => Entry::new(&listed.name, EntryKind::File, listed.uncompressed),
        Kind::Folder => Entry::new(&listed.name, EntryKind::Directory, 0),
        Kind::Link => {
            let target = target(content, limits)?;
            let kind = EntryKind::SymbolicLink(String::from_utf8_lossy(&target).into_owned());
            Entry::new(&listed.name, kind, listed.uncompressed).with_target(&target)
        }
    };
    path::check(&entry, Links::Inside)?;
    names::check(&entry)?;
    if listed.kind == Kind::File {
        visit(&entry, content)?;
    } else {
        visit(&entry, &mut io::empty())?;
    }
    io::copy(content, &mut io::sink())?;
    Ok(entry)
}

/// The target of a link, which is its content, read within the limit of a link: not empty and
/// without a zero byte.
fn target(content: &mut impl Read, limits: Limits) -> Result<Vec<u8>, ArchiveError> {
    let mut target = Vec::new();
    let longest = limits.link_bytes();
    content.take(longest.saturating_add(1)).read_to_end(&mut target)?;
    if u64::try_from(target.len()).unwrap_or(u64::MAX) > longest {
        return Err(Limit::LinkLength.into());
    }
    if target.is_empty() || target.contains(&0) {
        return Err(ArchiveError::Ambiguous);
    }
    Ok(target)
}

/// The bytes of an entry, as they are or inflated.
enum Bytes<R> {
    Stored(Take<R>),
    Deflated(Inflated<Take<R>>),
}

impl<R: BufRead> Read for Bytes<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Stored(bytes) => bytes.read(buffer),
            Self::Deflated(bytes) => bytes.read(buffer),
        }
    }
}

impl<R> Bytes<R> {
    /// How many compressed bytes are not read yet.
    fn left(&mut self) -> u64 {
        match self {
            Self::Stored(bytes) => bytes.limit(),
            Self::Deflated(bytes) => bytes.source().limit(),
        }
    }
}

/// The content of an entry. It gives no more bytes than the entry declares, and its end is only
/// reached with its size and its checksum, at the end of its compressed bytes.
struct Content<R> {
    bytes: CrcReader<Bytes<R>>,
    checksum: u32,
    /// How many bytes it still has to give.
    remaining: u64,
    tripwire: Tripwire,
}

impl<R: BufRead> Content<R> {
    fn new(reader: R, listed: &Listed, tripwire: Tripwire) -> Self {
        let compressed = reader.take(listed.compressed);
        let bytes = match listed.method {
            Method::Stored => Bytes::Stored(compressed),
            Method::Deflated => Bytes::Deflated(Inflated::new(compressed)),
        };
        Self {
            bytes: CrcReader::new(bytes),
            checksum: listed.checksum,
            remaining: listed.uncompressed,
            tripwire,
        }
    }
}

impl<R: BufRead> Read for Content<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = match self.bytes.read(buffer) {
            Ok(read) => read,
            Err(error) if matches!(error.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) => {
                return Err(self.tripwire.trip(Stop::AnotherForm));
            }
            Err(error) => return Err(error),
        };
        let is_end = read == 0 && !buffer.is_empty();
        let counted = u64::try_from(read).unwrap_or(u64::MAX);
        let remaining = self.remaining.checked_sub(counted);
        let is_whole = || self.remaining == 0 && self.bytes.crc().sum() == self.checksum;
        if remaining.is_none() || (is_end && !(is_whole() && self.bytes.get_mut().left() == 0)) {
            return Err(self.tripwire.trip(Stop::AnotherForm));
        }
        self.remaining = remaining.unwrap_or_default();
        Ok(read)
    }
}

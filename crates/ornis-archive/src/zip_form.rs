//! The form of a zip archive (DLV-3.10, DLV-3.11): each entry has the same name, method and sizes
//! in its local header and in the central directory, and the archive holds nothing that the
//! directory does not list. Some readers use the one, and some the other.

use crate::error::ArchiveError;
use crate::limits::{Limit, Limits};
use crate::zip_directory::Directory;
use crate::zip_fields::{Fields, is, real};
use std::io::{self, BufReader, Read, Seek, SeekFrom};

const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const DESCRIPTOR_SIGNATURE: u32 = 0x0807_4b50;
/// The fixed part of a header of the central directory, and of a local one.
const CENTRAL_BYTES: usize = 46;
const LOCAL_BYTES: usize = 30;
/// The bit of the flags that says that the sizes come after the content.
const SIZES_AFTER: u16 = 1 << 3;
/// The bits of the flags of an encrypted entry, of a strongly encrypted one and of a hidden header.
const ENCRYPTED: u16 = 1 | 1 << 6 | 1 << 13;
/// The longest sizes that follow a content.
const LONGEST_DESCRIPTOR: u64 = 24;

/// The systems that make an entry: DOS, Unix, and Windows by the number of the format, by that
/// of Info-ZIP and Go, and by that of its long names on DOS.
const UNIX: u8 = 3;
const SYSTEMS: [u8; 5] = [0, UNIX, 10, 11, 14];

/// The type of a file in the mode of Unix, which some tools of Windows write too, and the folder
/// of the attributes of DOS.
const TYPE_BITS: u32 = 0o170_000;
const REGULAR_TYPE: u32 = 0o100_000;
const FOLDER_TYPE: u32 = 0o040_000;
const LINK_TYPE: u32 = 0o120_000;
const DOS_FOLDER: u32 = 1 << 4;

/// How the content of an entry is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Stored,
    Deflated,
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Folder,
    Link,
}

/// An entry as the central directory lists it.
#[derive(Clone, Debug)]
pub(crate) struct Listed {
    pub(crate) name: Vec<u8>,
    pub(crate) kind: Kind,
    pub(crate) method: Method,
    pub(crate) checksum: u32,
    pub(crate) compressed: u64,
    pub(crate) uncompressed: u64,
    /// Where its local header starts.
    start: u64,
    /// Where its content starts, once the local header is read.
    pub(crate) content: u64,
}

fn read_bytes(reader: &mut impl Read, length: usize) -> Result<Vec<u8>, ArchiveError> {
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// The method of an entry with these flags, which is not encrypted and has no sizes after a
/// content that does not say itself where it ends.
fn method(flags: u16, method: u16) -> Result<Method, ArchiveError> {
    let method = match method {
        0 => Method::Stored,
        8 => Method::Deflated,
        _ => return Err(ArchiveError::Ambiguous),
    };
    is(flags & ENCRYPTED == 0 && (method == Method::Deflated || flags & SIZES_AFTER == 0))?;
    Ok(method)
}

/// What an entry is, by the end of its name; its attributes may not say otherwise.
fn kind(name: &[u8], system: u8, attributes: u32) -> Result<Kind, ArchiveError> {
    let unix_type = attributes >> 16 & TYPE_BITS;
    if name.ends_with(b"/") {
        is(matches!(unix_type, 0 | FOLDER_TYPE))?;
        return Ok(Kind::Folder);
    }
    is(attributes & DOS_FOLDER == 0)?;
    match unix_type {
        0 | REGULAR_TYPE => Ok(Kind::File),
        LINK_TYPE if system == UNIX => Ok(Kind::Link),
        _ => Err(ArchiveError::Ambiguous),
    }
}

/// Reads the next header of the central directory and tells how many bytes it takes.
fn listed(reader: &mut impl Read, limits: Limits) -> Result<(Listed, u64), ArchiveError> {
    let header = read_bytes(reader, CENTRAL_BYTES)?;
    let mut fields = Fields(&header);
    is(fields.u32()? == CENTRAL_SIGNATURE)?;
    let [_, system] = fields.u16()?.to_le_bytes();
    is(SYSTEMS.contains(&system))?;
    let _version_needed = fields.u16()?;
    let method = method(fields.u16()?, fields.u16()?)?;
    let _time = fields.u32()?;
    let checksum = fields.u32()?;
    let sizes = [fields.u32()?, fields.u32()?];
    let [name, extra] = [fields.u16()?, fields.u16()?];
    let [comment, disk] = [fields.u16()?, fields.u16()?];
    is(comment == 0 && disk == 0)?;
    let _internal_attributes = fields.u16()?;
    let attributes = fields.u32()?;
    let start = fields.u32()?;
    if u64::from(name) > limits.path_bytes() {
        return Err(Limit::PathLength.into());
    }
    let [name, extra] = [name, extra].map(usize::from);
    let length = CENTRAL_BYTES.saturating_add(name).saturating_add(extra);
    let name = read_bytes(reader, name)?;
    let extra = read_bytes(reader, extra)?;
    let [uncompressed, compressed, start] = real([sizes[1], sizes[0], start], &extra)?;
    let kind = kind(&name, system, attributes)?;
    is(kind != Kind::Folder || uncompressed == 0)?;
    let entry = Listed {
        name,
        kind,
        method,
        checksum,
        compressed,
        uncompressed,
        start,
        content: 0,
    };
    Ok((entry, u64::try_from(length).unwrap_or(u64::MAX)))
}

/// Compares the local header of an entry with the central one, and finds its content. The entry
/// takes every byte up to `next`, where what follows it starts.
fn check_local(reader: &mut (impl Read + Seek), entry: &mut Listed, next: u64) -> Result<(), ArchiveError> {
    reader.seek(SeekFrom::Start(entry.start))?;
    let header = read_bytes(reader, LOCAL_BYTES)?;
    let mut fields = Fields(&header);
    is(fields.u32()? == LOCAL_SIGNATURE)?;
    let _version_needed = fields.u16()?;
    let flags = fields.u16()?;
    is(method(flags, fields.u16()?)? == entry.method)?;
    let _time = fields.u32()?;
    let checksum = fields.u32()?;
    let sizes = [fields.u32()?, fields.u32()?];
    let [name, extra] = [fields.u16()?, fields.u16()?].map(usize::from);
    is(name == entry.name.len())?;
    is(read_bytes(reader, name)? == entry.name)?;
    let extra = read_bytes(reader, extra)?;
    let [uncompressed, compressed] = real([sizes[1], sizes[0]], &extra)?;
    let given = [u64::from(checksum), compressed, uncompressed];
    let expected = [u64::from(entry.checksum), entry.compressed, entry.uncompressed];
    let has_sizes_after = flags & SIZES_AFTER != 0;
    is(given
        .iter()
        .zip(expected)
        .all(|(given, expected)| *given == expected || (has_sizes_after && *given == 0)))?;
    entry.content = reader.stream_position()?;
    let end = entry.content.checked_add(entry.compressed);
    let left = end
        .and_then(|end| next.checked_sub(end))
        .ok_or(ArchiveError::Ambiguous)?;
    if has_sizes_after {
        check_descriptor(reader, entry, left)
    } else {
        is(left == 0)
    }
}

/// Checks the sizes that follow a content, which take all these bytes: with or without a
/// signature, in 4 or 8 bytes each.
fn check_descriptor(reader: &mut (impl Read + Seek), entry: &Listed, length: u64) -> Result<(), ArchiveError> {
    is(length <= LONGEST_DESCRIPTOR)?;
    reader.seek(SeekFrom::Start(entry.content.saturating_add(entry.compressed)))?;
    let bytes = read_bytes(reader, usize::try_from(length).unwrap_or(usize::MAX))?;
    let mut fields = Fields(&bytes);
    if matches!(length, 16 | 24) {
        is(fields.u32()? == DESCRIPTOR_SIGNATURE)?;
    }
    is(fields.u32()? == entry.checksum)?;
    let sizes = if length >= 20 {
        [fields.u64()?, fields.u64()?]
    } else {
        [u64::from(fields.u32()?), u64::from(fields.u32()?)]
    };
    is(sizes == [entry.compressed, entry.uncompressed] && fields.0.is_empty())
}

/// Checks the form of an archive, and gives its entries in the order of the central directory.
/// The entries, one after the other, take every byte before the directory.
pub(crate) fn check(
    reader: &mut (impl Read + Seek),
    directory: Directory,
    limits: Limits,
) -> Result<Vec<Listed>, ArchiveError> {
    let mut entries = Vec::new();
    reader.seek(SeekFrom::Start(directory.start))?;
    let mut position = directory.start;
    let mut buffered = BufReader::new(&mut *reader);
    for _ in 0..directory.entries {
        let (entry, length) = listed(&mut buffered, limits).map_err(as_another_form)?;
        position = position.saturating_add(length);
        entries.push(entry);
    }
    is(position == directory.end)?;
    let mut order: Vec<&mut Listed> = entries.iter_mut().collect();
    order.sort_by_key(|entry| entry.start);
    let nexts: Vec<u64> = order.iter().map(|entry| entry.start).chain([directory.start]).collect();
    is(nexts.first() == Some(&0))?;
    for (entry, next) in order.into_iter().zip(nexts.into_iter().skip(1)) {
        check_local(reader, entry, next).map_err(as_another_form)?;
    }
    Ok(entries)
}

/// A header that the archive ends in the middle of is not where the directory says.
fn as_another_form(error: ArchiveError) -> ArchiveError {
    match error {
        ArchiveError::Unreadable(error) if error.kind() == io::ErrorKind::UnexpectedEof => ArchiveError::Ambiguous,
        error => error,
    }
}

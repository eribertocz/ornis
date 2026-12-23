//! The form of a zip archive (DLV-3.10): each entry has the same name, method and sizes in its
//! local header and in the central directory, and the archive holds nothing that the directory
//! does not list. Some readers use the one, and some the other.

use crate::error::ArchiveError;
use crate::limits::{Limit, Limits};
use std::io::{self, BufReader, Read, Seek, SeekFrom};

const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const DESCRIPTOR_SIGNATURE: u32 = 0x0807_4b50;
/// The fixed part of a header of the central directory, and of a local one.
const CENTRAL_BYTES: usize = 46;
const LOCAL_BYTES: usize = 30;
/// The bit of the flags that says that the sizes come after the content.
const SIZES_AFTER: u16 = 1 << 3;
/// What a size or a position holds when the Zip64 field has the real one.
const IN_ZIP64: u32 = u32::MAX;
/// The extra fields that this reader looks at: the Zip64 one, and another name for the entry.
const ZIP64_FIELD: u16 = 0x0001;
const NAME_FIELD: u16 = 0x7075;

/// The central directory of an archive: how many entries it lists, where it starts and where
/// what follows it does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Directory {
    pub(crate) entries: u64,
    pub(crate) start: u64,
    pub(crate) end: u64,
}

/// An entry as the central directory lists it.
struct Listed {
    name: Vec<u8>,
    method: u16,
    checksum: u32,
    compressed: u64,
    uncompressed: u64,
    start: u64,
}

/// The fields of a header, read one after the other.
struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn take<const LENGTH: usize>(&mut self) -> Result<[u8; LENGTH], ArchiveError> {
        let (taken, rest) = self.0.split_first_chunk().ok_or(ArchiveError::Ambiguous)?;
        self.0 = rest;
        Ok(*taken)
    }

    fn u16(&mut self) -> Result<u16, ArchiveError> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Result<u32, ArchiveError> {
        self.take().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, ArchiveError> {
        self.take().map(u64::from_le_bytes)
    }
}

fn read_bytes(reader: &mut impl Read, length: usize) -> Result<Vec<u8>, ArchiveError> {
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn is(expected: bool) -> Result<(), ArchiveError> {
    if expected { Ok(()) } else { Err(ArchiveError::Ambiguous) }
}

/// The content of an extra field of this kind, given at most once.
fn extra_field(extra: &[u8], wanted: u16) -> Result<Option<&[u8]>, ArchiveError> {
    let mut fields = Fields(extra);
    let mut found = None;
    while !fields.0.is_empty() {
        let kind = fields.u16()?;
        let length = usize::from(fields.u16()?);
        let (content, rest) = fields.0.split_at_checked(length).ok_or(ArchiveError::Ambiguous)?;
        fields.0 = rest;
        if kind == wanted {
            is(found.replace(content).is_none())?;
        }
    }
    Ok(found)
}

/// Whether the extra fields give the entry no other name than the one of its header.
fn has_one_name(extra: &[u8], name: &[u8]) -> Result<(), ArchiveError> {
    // Its version and the checksum of the first name come before the other name.
    let other = extra_field(extra, NAME_FIELD)?;
    is(other.is_none_or(|field| field.get(5..) == Some(name)))
}

/// The real sizes and position of a header, from the Zip64 field for those marked.
fn real<const COUNT: usize>(marked: [u32; COUNT], extra: &[u8]) -> Result<[u64; COUNT], ArchiveError> {
    let mut zip64 = Fields(extra_field(extra, ZIP64_FIELD)?.unwrap_or_default());
    let mut real = marked.map(u64::from);
    for (value, marked) in real.iter_mut().zip(marked) {
        if marked == IN_ZIP64 {
            *value = zip64.u64()?;
        }
    }
    Ok(real)
}

/// Reads the next header of the central directory and tells how many bytes it takes.
fn listed(reader: &mut impl Read, limits: Limits) -> Result<(Listed, u64), ArchiveError> {
    let header = read_bytes(reader, CENTRAL_BYTES)?;
    let mut fields = Fields(&header);
    is(fields.u32()? == CENTRAL_SIGNATURE)?;
    let [_versions, _flags] = [fields.u32()?, u32::from(fields.u16()?)];
    let method = fields.u16()?;
    let _time = fields.u32()?;
    let checksum = fields.u32()?;
    let sizes = [fields.u32()?, fields.u32()?];
    let [name, extra, comment] = [fields.u16()?, fields.u16()?, fields.u16()?];
    is(fields.u16()? == 0)?;
    let _attributes = [u32::from(fields.u16()?), fields.u32()?];
    let start = fields.u32()?;
    if u64::from(name) > limits.path_bytes() {
        return Err(Limit::PathLength.into());
    }
    let lengths = [name, extra, comment].map(usize::from);
    let name = read_bytes(reader, lengths[0])?;
    let extra = read_bytes(reader, lengths[1])?;
    read_bytes(reader, lengths[2])?;
    has_one_name(&extra, &name)?;
    let [uncompressed, compressed, start] = real([sizes[1], sizes[0], start], &extra)?;
    let length = lengths
        .iter()
        .fold(CENTRAL_BYTES, |total, length| total.saturating_add(*length));
    let entry = Listed {
        name,
        method,
        checksum,
        compressed,
        uncompressed,
        start,
    };
    Ok((entry, u64::try_from(length).unwrap_or(u64::MAX)))
}

/// Compares the local header of an entry with the central one, and gives the position after its
/// content and what follows it.
fn local_end(reader: &mut (impl Read + Seek), entry: &Listed) -> Result<u64, ArchiveError> {
    let header = read_bytes(reader, LOCAL_BYTES)?;
    let mut fields = Fields(&header);
    is(fields.u32()? == LOCAL_SIGNATURE)?;
    let [_version, flags] = [fields.u16()?, fields.u16()?];
    is(fields.u16()? == entry.method)?;
    let _time = fields.u32()?;
    let checksum = fields.u32()?;
    let sizes = [fields.u32()?, fields.u32()?];
    let [name, extra] = [fields.u16()?, fields.u16()?].map(usize::from);
    is(name == entry.name.len())?;
    is(read_bytes(reader, name)? == entry.name)?;
    let extra = read_bytes(reader, extra)?;
    has_one_name(&extra, &entry.name)?;
    let [uncompressed, compressed] = real([sizes[1], sizes[0]], &extra)?;
    let given = (checksum, compressed, uncompressed);
    let expected = (entry.checksum, entry.compressed, entry.uncompressed);
    let after = flags & SIZES_AFTER != 0;
    is(given == expected || (after && given == (0, 0, 0)))?;
    let content = i64::try_from(entry.compressed).map_err(|_| ArchiveError::Ambiguous)?;
    let end = reader.seek(SeekFrom::Current(content))?;
    if after {
        descriptor_end(reader, entry, end)
    } else {
        Ok(end)
    }
}

/// The position after the sizes that follow a content at `start`: with or without a signature, in
/// 4 or 8 bytes each.
fn descriptor_end(reader: &mut impl Read, entry: &Listed, start: u64) -> Result<u64, ArchiveError> {
    let mut bytes = Vec::new();
    reader.take(24).read_to_end(&mut bytes)?;
    let mut fields = Fields(&bytes);
    let mut length = 12_u64;
    let first = fields.u32()?;
    if first == DESCRIPTOR_SIGNATURE && entry.checksum != DESCRIPTOR_SIGNATURE {
        length = 16;
        is(fields.u32()? == entry.checksum)?;
    } else {
        is(first == entry.checksum)?;
    }
    let sizes = [entry.compressed, entry.uncompressed];
    let short = Fields(fields.0).sizes(false).ok();
    if short != Some(sizes) {
        is(fields.sizes(true)? == sizes)?;
        length = length.saturating_add(8);
    }
    Ok(start.saturating_add(length))
}

impl Fields<'_> {
    /// Two sizes, of 8 bytes each or of 4.
    fn sizes(&mut self, long: bool) -> Result<[u64; 2], ArchiveError> {
        if long {
            Ok([self.u64()?, self.u64()?])
        } else {
            Ok([u64::from(self.u32()?), u64::from(self.u32()?)])
        }
    }
}

/// Checks the form of an archive, and gives the names of its entries in the order of the central
/// directory. The entries, one after the other, take every byte before the directory.
pub(crate) fn check(
    reader: &mut (impl Read + Seek),
    directory: Directory,
    limits: Limits,
) -> Result<Vec<Vec<u8>>, ArchiveError> {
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
    let mut order: Vec<&Listed> = entries.iter().collect();
    order.sort_by_key(|entry| entry.start);
    let mut end = 0;
    for entry in order {
        is(entry.start == end)?;
        reader.seek(SeekFrom::Start(end))?;
        end = local_end(reader, entry).map_err(as_another_form)?;
    }
    is(end == directory.start)?;
    Ok(entries.into_iter().map(|entry| entry.name).collect())
}

/// A header that the archive ends in the middle of is not where the directory says.
fn as_another_form(error: ArchiveError) -> ArchiveError {
    match error {
        ArchiveError::Unreadable(error) if error.kind() == io::ErrorKind::UnexpectedEof => ArchiveError::Ambiguous,
        error => error,
    }
}

//! The end of a zip archive, which says where its central directory is and how many entries it
//! lists (DLV-3.10).

use crate::error::ArchiveError;
use crate::zip_fields::{Fields, IN_ZIP64, is};
use std::io::{self, Read, Seek, SeekFrom};

/// The signature of the end of central directory record.
const END_SIGNATURE: &[u8] = b"PK\x05\x06";
/// The signature of the locator of the Zip64 end of central directory record.
const LOCATOR_SIGNATURE: &[u8] = b"PK\x06\x07";
/// The signature of the Zip64 end of central directory record.
const ZIP64_SIGNATURE: &[u8] = b"PK\x06\x06";
/// The end record is 22 bytes, followed by a comment of at most 65 535 bytes.
const END_RECORD: u64 = 22;
const LONGEST_COMMENT: u64 = 65_535;
const LOCATOR: u64 = 20;
const ZIP64_RECORD: u64 = 56;
/// What the Zip64 record says of its own size, which leaves out its first two fields.
const ZIP64_REST: u64 = ZIP64_RECORD - 12;
/// The number of entries in the end record when the Zip64 record holds the real one.
const COUNT_IN_ZIP64: u16 = u16::MAX;

/// The central directory of an archive: how many entries it lists, where it starts and where
/// what follows it does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Directory {
    pub(crate) entries: u64,
    pub(crate) start: u64,
    pub(crate) end: u64,
}

/// The central directory that the end of the archive declares, in the end record or, when that
/// holds a mark of Zip64, in the Zip64 record. Nothing follows the end record, nothing is
/// between it and the directory but the Zip64 records, and the archive is on one disk.
pub(crate) fn directory(reader: &mut (impl Read + Seek)) -> Result<Directory, ArchiveError> {
    let length = reader.seek(SeekFrom::End(0))?;
    let tail_length = length.min(END_RECORD.saturating_add(LONGEST_COMMENT));
    let tail_start = length.saturating_sub(tail_length);
    let tail = read_at(reader, tail_start, tail_length)?;
    let shortest = usize::try_from(END_RECORD).unwrap_or(usize::MAX);
    let position = tail
        .windows(shortest)
        .rposition(|window| window.starts_with(END_SIGNATURE))
        .ok_or_else(not_a_zip)?;
    let end = tail_start.saturating_add(u64::try_from(position).unwrap_or(u64::MAX));
    is(end.saturating_add(END_RECORD) == length)?;
    let mut fields = Fields(tail.get(position..).unwrap_or_default());
    fields.u32()?;
    let disks = [fields.u16()?, fields.u16()?];
    let counts = [fields.u16()?, fields.u16()?];
    let [size, start] = [fields.u32()?, fields.u32()?];
    is(fields.u16()? == 0 && disks == [0, 0])?;
    if counts.contains(&COUNT_IN_ZIP64) || [size, start].contains(&IN_ZIP64) {
        let directory = zip64_directory(reader, end)?;
        let same_count = |count| count == COUNT_IN_ZIP64 || u64::from(count) == directory.entries;
        let size_is = |size, real| size == IN_ZIP64 || u64::from(size) == real;
        is(counts.into_iter().all(same_count))?;
        is(size_is(size, directory.end.saturating_sub(directory.start)) && size_is(start, directory.start))?;
        return Ok(directory);
    }
    is(counts[0] == counts[1])?;
    let start = u64::from(start);
    is(start.checked_add(u64::from(size)) == Some(end))?;
    let entries = u64::from(counts[1]);
    Ok(Directory { entries, start, end })
}

/// The central directory that the Zip64 records before the end record declare.
fn zip64_directory(reader: &mut (impl Read + Seek), end_record: u64) -> Result<Directory, ArchiveError> {
    let locator_position = end_record.checked_sub(LOCATOR).ok_or_else(not_a_zip)?;
    let locator = read_at(reader, locator_position, LOCATOR)?;
    let mut fields = Fields(locator.strip_prefix(LOCATOR_SIGNATURE).ok_or_else(not_a_zip)?);
    let disk = fields.u32()?;
    let end = fields.u64()?;
    is(fields.u32()? == 1)?;
    let record = read_at(reader, end, ZIP64_RECORD)?;
    let mut fields = Fields(record.strip_prefix(ZIP64_SIGNATURE).ok_or_else(not_a_zip)?);
    is(fields.u64()? == ZIP64_REST)?;
    let _versions = fields.u32()?;
    let disks = [disk, fields.u32()?, fields.u32()?];
    let counts = [fields.u64()?, fields.u64()?];
    let [size, start] = [fields.u64()?, fields.u64()?];
    is(disks == [0; 3] && counts[0] == counts[1])?;
    is(end.checked_add(ZIP64_RECORD) == Some(locator_position))?;
    is(start.checked_add(size) == Some(end))?;
    let entries = counts[1];
    Ok(Directory { entries, start, end })
}

fn not_a_zip() -> ArchiveError {
    ArchiveError::Unreadable(io::Error::from(io::ErrorKind::InvalidData))
}

fn read_at(reader: &mut (impl Read + Seek), position: u64, length: u64) -> Result<Vec<u8>, ArchiveError> {
    reader.seek(SeekFrom::Start(position))?;
    let mut bytes = Vec::new();
    reader.take(length).read_to_end(&mut bytes)?;
    Ok(bytes)
}

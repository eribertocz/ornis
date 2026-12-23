//! Zip archives (DLV-3.2), whose number of entries is read from the end of the archive before
//! the central directory is read.

use crate::Visit;
use crate::counting::Declared;
use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;
use crate::limits::{Limits, Tally};
use crate::path::{self, Links};
use std::io::{self, Read, Seek, SeekFrom};

/// The signature of the end of central directory record.
const END_SIGNATURE: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
/// The signature of the locator of the Zip64 end of central directory record.
const ZIP64_LOCATOR_SIGNATURE: [u8; 4] = [0x50, 0x4b, 0x06, 0x07];
/// The signature of the Zip64 end of central directory record.
const ZIP64_END_SIGNATURE: [u8; 4] = [0x50, 0x4b, 0x06, 0x06];
/// The end record is 22 bytes, followed by a comment of at most 65 535 bytes.
const END_RECORD: u64 = 22;
const LONGEST_COMMENT: u64 = 65_535;
const ZIP64_LOCATOR: u64 = 20;
/// The number of entries in the end record when the Zip64 record holds the real one.
const ZIP64_MARK: u16 = 0xffff;

/// Reads a zip archive entry by entry, within the limits, and gives every entry it accepts to
/// the visitor. It returns the entries, in the order of the central directory.
pub fn read_zip(mut reader: impl Read + Seek, limits: Limits, visit: Visit<'_>) -> Result<Vec<Entry>, ArchiveError> {
    let mut tally = Tally::new(limits);
    tally.admit_count(declared_entries(&mut reader)?)?;
    reader.seek(SeekFrom::Start(0))?;
    let mut archive = zip::ZipArchive::new(reader).map_err(unreadable)?;
    let mut listing = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(unreadable)?;
        tally.admit(file.name_raw(), file.size())?;
        tally.admit_ratio(file.size(), file.compressed_size())?;
        let size = file.size();
        let kind = kind(&mut file, tally.limits())?;
        let entry = Entry::new(file.name_raw(), kind, size);
        path::check(&entry, Links::Inside)?;
        if matches!(entry.kind(), EntryKind::File) {
            visit(&entry, &mut Declared::new(&mut file, size))?;
        } else {
            visit(&entry, &mut io::empty())?;
        }
        listing.push(entry);
    }
    Ok(listing)
}

fn unreadable(error: zip::result::ZipError) -> ArchiveError {
    ArchiveError::Unreadable(io::Error::other(error))
}

/// What a zip entry is; the target of a link is its content, read within the limit of a link.
fn kind<R: Read>(file: &mut zip::read::ZipFile<'_, R>, limits: Limits) -> Result<EntryKind, ArchiveError> {
    if file.is_dir() {
        return Ok(EntryKind::Directory);
    }
    if !file.is_symlink() {
        return Ok(EntryKind::File);
    }
    let mut target = Vec::new();
    let size = file.size();
    Declared::new(&mut *file, size)
        .take(limits.link_bytes().saturating_add(1))
        .read_to_end(&mut target)?;
    if u64::try_from(target.len()).unwrap_or(u64::MAX) > limits.link_bytes() {
        return Err(crate::limits::Limit::LinkLength.into());
    }
    Ok(EntryKind::SymbolicLink(String::from_utf8_lossy(&target).into_owned()))
}

/// The number of entries the end of the archive declares, from the end record or, when that
/// holds the Zip64 mark, from the Zip64 record.
fn declared_entries(reader: &mut (impl Read + Seek)) -> Result<u64, ArchiveError> {
    let length = reader.seek(SeekFrom::End(0))?;
    let tail_length = length.min(END_RECORD.saturating_add(LONGEST_COMMENT));
    let tail_start = length.saturating_sub(tail_length);
    let tail = read_at(reader, tail_start, tail_length)?;
    let end = tail
        .windows(END_SIGNATURE.len())
        .rposition(|window| window == END_SIGNATURE)
        .filter(|position| tail.len().saturating_sub(*position) >= 22)
        .ok_or_else(not_a_zip)?;
    let count = u16_at(&tail, end.saturating_add(10)).ok_or_else(not_a_zip)?;
    if count != ZIP64_MARK {
        return Ok(u64::from(count));
    }
    let end_position = tail_start.saturating_add(u64::try_from(end).unwrap_or(u64::MAX));
    let locator_position = end_position.checked_sub(ZIP64_LOCATOR).ok_or_else(not_a_zip)?;
    let locator = read_at(reader, locator_position, ZIP64_LOCATOR)?;
    if locator.get(..4) != Some(&ZIP64_LOCATOR_SIGNATURE[..]) {
        return Err(not_a_zip());
    }
    let record_position = u64_at(&locator, 8).ok_or_else(not_a_zip)?;
    let record = read_at(reader, record_position, 40)?;
    if record.get(..4) != Some(&ZIP64_END_SIGNATURE[..]) {
        return Err(not_a_zip());
    }
    u64_at(&record, 32).ok_or_else(not_a_zip)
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

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let field = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(field.try_into().ok()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    let field = bytes.get(at..at.checked_add(8)?)?;
    Some(u64::from_le_bytes(field.try_into().ok()?))
}

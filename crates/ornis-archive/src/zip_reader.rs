//! Zip archives (DLV-3.2), whose number of entries is read from the end of the archive before
//! the central directory is read, and whose form is checked before any entry (DLV-3.10).

use crate::Visit;
use crate::counting::Declared;
use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;
use crate::limits::{Limits, Tally};
use crate::one_path;
use crate::path::{self, Links};
use crate::zip_form::{self, Directory};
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
const ZIP64_RECORD: u64 = 56;
/// The number of entries in the end record when the Zip64 record holds the real one.
const ZIP64_MARK: u16 = 0xffff;

/// Reads a zip archive entry by entry, within the limits, and gives every entry it accepts to
/// the visitor. It returns the entries, in the order of the central directory.
pub fn read_zip(mut reader: impl Read + Seek, limits: Limits, visit: Visit<'_>) -> Result<Vec<Entry>, ArchiveError> {
    let mut tally = Tally::new(limits);
    let directory = directory(&mut reader)?;
    tally.admit_count(directory.entries)?;
    let names = zip_form::check(&mut reader, directory, limits)?;
    reader.seek(SeekFrom::Start(0))?;
    let mut archive = zip::ZipArchive::new(reader).map_err(unreadable)?;
    // The library keeps one entry of each name.
    if archive.len() != names.len() {
        return Err(ArchiveError::Ambiguous);
    }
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
    one_path::check(&listing)?;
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

/// The central directory that the end of the archive declares, in the end record or, when that
/// holds the Zip64 mark, in the Zip64 record. Nothing follows the end record, and nothing is
/// between it and the directory but the Zip64 records.
fn directory(reader: &mut (impl Read + Seek)) -> Result<Directory, ArchiveError> {
    let length = reader.seek(SeekFrom::End(0))?;
    let tail_length = length.min(END_RECORD.saturating_add(LONGEST_COMMENT));
    let tail_start = length.saturating_sub(tail_length);
    let tail = read_at(reader, tail_start, tail_length)?;
    let end = tail
        .windows(END_SIGNATURE.len())
        .rposition(|window| window == END_SIGNATURE)
        .filter(|position| tail.len().saturating_sub(*position) >= 22)
        .ok_or_else(not_a_zip)?;
    let field = |at: usize| end.saturating_add(at);
    let count = u16_at(&tail, field(10)).ok_or_else(not_a_zip)?;
    let [size, start] = [12, 16].map(|at| u32_at(&tail, field(at)));
    let end_position = tail_start.saturating_add(u64::try_from(end).unwrap_or(u64::MAX));
    let has_zip64 = count == ZIP64_MARK || size == Some(u32::MAX) || start == Some(u32::MAX);
    let directory = if has_zip64 {
        zip64_directory(reader, end_position)?
    } else {
        Directory {
            entries: u64::from(count),
            start: u64::from(start.ok_or_else(not_a_zip)?),
            end: end_position,
        }
    };
    let size = if has_zip64 { None } else { size.map(u64::from) };
    let has_its_size = size.is_none_or(|size| directory.start.checked_add(size) == Some(directory.end));
    let one_disk = tail.get(field(4)..field(8)) == Some(&[0; 4]) || has_zip64;
    if end_position.saturating_add(END_RECORD) != length || !has_its_size || !one_disk {
        return Err(ArchiveError::Ambiguous);
    }
    Ok(directory)
}

/// The central directory that the Zip64 records before the end record declare.
fn zip64_directory(reader: &mut (impl Read + Seek), end_position: u64) -> Result<Directory, ArchiveError> {
    let locator_position = end_position.checked_sub(ZIP64_LOCATOR).ok_or_else(not_a_zip)?;
    let locator = read_at(reader, locator_position, ZIP64_LOCATOR)?;
    if locator.get(..4) != Some(&ZIP64_LOCATOR_SIGNATURE[..]) {
        return Err(not_a_zip());
    }
    let end = u64_at(&locator, 8).ok_or_else(not_a_zip)?;
    let record = read_at(reader, end, ZIP64_RECORD)?;
    if record.get(..4) != Some(&ZIP64_END_SIGNATURE[..]) {
        return Err(not_a_zip());
    }
    let value = |at: usize| u64_at(&record, at).ok_or_else(not_a_zip);
    let [entries, size, start] = [value(32)?, value(40)?, value(48)?];
    let is_whole = end.checked_add(ZIP64_RECORD) == Some(locator_position) && start.checked_add(size) == Some(end);
    if !is_whole {
        return Err(ArchiveError::Ambiguous);
    }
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

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let field = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(field.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(field.try_into().ok()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    let field = bytes.get(at..at.checked_add(8)?)?;
    Some(u64::from_le_bytes(field.try_into().ok()?))
}

//! Archives with fixed times, owners and modes, so that the same entries give the same bytes on
//! every platform: gzip-compressed tar, plain tar and zip.

use crate::error::FixtureError;
use flate2::{Compression, GzBuilder};
use std::io::{Cursor, Write};

/// The modification time of every entry: 2026-01-01T00:00:00Z.
const FIXED_TIME: u64 = 1_767_225_600;
/// The compression level of every archive.
const LEVEL: u32 = 6;
/// The operating system byte of the gzip header: unknown, the same on every platform.
const GZIP_UNKNOWN_SYSTEM: u8 = 255;

/// What an archive entry is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EntryKind {
    /// A regular file, a program when executable.
    File { content: Vec<u8>, executable: bool },
    /// A directory.
    Directory,
    /// A symbolic link to a target.
    Link { target: String },
    /// A hard link to another entry, only in a tar archive.
    HardLink { target: String },
}

/// An archive entry: its path, written as given, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) path: String,
    pub(crate) kind: EntryKind,
}

impl Entry {
    pub(crate) fn file(path: impl Into<String>, content: impl Into<Vec<u8>>, executable: bool) -> Self {
        let content = content.into();
        Self {
            path: path.into(),
            kind: EntryKind::File { content, executable },
        }
    }
}

/// The bytes of a gzip stream of the data, with no time and no name in its header.
pub(crate) fn gzip(data: &[u8]) -> Result<Vec<u8>, FixtureError> {
    let mut encoder = GzBuilder::new()
        .mtime(0)
        .operating_system(GZIP_UNKNOWN_SYSTEM)
        .write(Vec::new(), Compression::new(LEVEL));
    encoder.write_all(data)?;
    Ok(encoder.finish()?)
}

/// A tar archive of the entries, in their order.
pub(crate) fn tar(entries: &[Entry]) -> Result<Vec<u8>, FixtureError> {
    let mut builder = tar::Builder::new(Vec::new());
    for entry in entries {
        let header = tar_header(entry)?;
        let content: &[u8] = match &entry.kind {
            EntryKind::File { content, .. } => content,
            EntryKind::Directory | EntryKind::Link { .. } | EntryKind::HardLink { .. } => &[],
        };
        builder.append(&header, content)?;
    }
    Ok(builder.into_inner()?)
}

/// A gzip-compressed tar archive of the entries.
pub(crate) fn tar_gzip(entries: &[Entry]) -> Result<Vec<u8>, FixtureError> {
    gzip(&tar(entries)?)
}

/// A header whose path and link are written byte for byte, so that a test can build the unsafe
/// entries of DLV-3.5 that a tar writer would refuse.
fn tar_header(entry: &Entry) -> Result<tar::Header, FixtureError> {
    let mut header = tar::Header::new_ustar();
    let (kind, mode, size) = match &entry.kind {
        EntryKind::File { content, executable } => {
            let mode = if *executable { 0o755 } else { 0o644 };
            (tar::EntryType::Regular, mode, content.len())
        }
        EntryKind::Directory => (tar::EntryType::Directory, 0o755, 0),
        EntryKind::Link { .. } => (tar::EntryType::Symlink, 0o777, 0),
        EntryKind::HardLink { .. } => (tar::EntryType::Link, 0o644, 0),
    };
    header.set_entry_type(kind);
    header.set_mode(mode);
    header.set_size(u64::try_from(size).unwrap_or(u64::MAX));
    header.set_mtime(FIXED_TIME);
    header.set_uid(0);
    header.set_gid(0);
    copy_field(&mut header.as_old_mut().name, &entry.path)?;
    if let EntryKind::Link { target } | EntryKind::HardLink { target } = &entry.kind {
        copy_field(&mut header.as_old_mut().linkname, target)?;
    }
    header.set_cksum();
    Ok(header)
}

fn copy_field(field: &mut [u8; 100], text: &str) -> Result<(), FixtureError> {
    let bytes = text.as_bytes();
    let place = field
        .get_mut(..bytes.len())
        .ok_or_else(|| FixtureError::EntryPath(text.to_owned()))?;
    place.copy_from_slice(bytes);
    Ok(())
}

/// A zip archive of the entries, deflated, with the earliest time of the format (1980-01-01) and
/// Unix modes.
pub(crate) fn zip(entries: &[Entry]) -> Result<Vec<u8>, FixtureError> {
    let time = zip::DateTime::DEFAULT;
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(i64::from(LEVEL)))
        .system(zip::System::Unix)
        .last_modified_time(time);
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for entry in entries {
        match &entry.kind {
            EntryKind::File { content, executable } => {
                let mode = if *executable { 0o755 } else { 0o644 };
                writer.start_file(&entry.path, options.unix_permissions(mode))?;
                writer.write_all(content)?;
            }
            EntryKind::Directory => writer.add_directory(&entry.path, options.unix_permissions(0o755))?,
            EntryKind::Link { target } => writer.add_symlink(&entry.path, target, options)?,
            EntryKind::HardLink { .. } => return Err(FixtureError::EntryPath(entry.path.clone())),
        }
    }
    Ok(writer.finish()?.into_inner())
}

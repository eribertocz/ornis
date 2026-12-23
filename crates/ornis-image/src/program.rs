//! The main program of the archive of a Linux platform, to compare with the image's.

use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, read_tar_gzip};
use ornis_release_files::Sha256;
use std::io::Read;

/// The SHA-256 of the regular file at the root of a gzip-compressed tar archive with this name,
/// such as `accipiter`, or `None` when the archive has none. The archive has one file for each path
/// (DLV-3.10).
pub fn archive_program_digest(archive: impl Read, program_file: &str) -> Result<Option<Sha256>, ArchiveError> {
    let mut found = None;
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        if matches!(entry.kind(), EntryKind::File) && entry.normalized_path() == program_file {
            found = Some(Sha256::of_reader(content)?);
        }
        Ok(())
    };
    read_tar_gzip(archive, Limits::DLV_14_11, &mut visit)?;
    Ok(found)
}

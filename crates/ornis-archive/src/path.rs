//! The paths and links of an archive that stay inside it (DLV-3.5).

use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;

/// The components of a path, with `/` and `\` both taken as separators, so that a path read on
/// Windows cannot escape either; empty and `.` components are left out.
pub(crate) fn components(path: &str) -> impl Iterator<Item = &str> {
    path.split(['/', '\\'])
        .filter(|component| !component.is_empty() && *component != ".")
}

/// Whether a path is absolute on any system: `/x`, `\x` or a drive such as `C:`.
fn is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    let rooted = matches!(bytes.first(), Some(b'/' | b'\\'));
    let drive = matches!(bytes, [letter, b':', ..] if letter.is_ascii_alphabetic());
    rooted || drive
}

/// Whether a path, read from a directory `depth` levels below the root of the archive, stays
/// inside the archive.
fn stays_inside(depth: usize, path: &str) -> bool {
    let mut depth = depth;
    for component in components(path) {
        if component == ".." {
            let Some(up) = depth.checked_sub(1) else {
                return false;
            };
            depth = up;
        } else {
            depth = depth.saturating_add(1);
        }
    }
    true
}

/// The entry when its path and its link stay inside the archive: no absolute path, no `..` in
/// the path, and a link whose target, read from where the link is, stays inside.
pub(crate) fn check(entry: &Entry) -> Result<(), ArchiveError> {
    let path = entry.path();
    let refuse = || ArchiveError::Unsafe(path.to_owned());
    if is_absolute(path) || components(path).any(|component| component == "..") {
        return Err(refuse());
    }
    let directory_depth = components(path).count().saturating_sub(1);
    let inside = match entry.kind() {
        EntryKind::SymbolicLink(target) => !is_absolute(target) && stays_inside(directory_depth, target),
        EntryKind::HardLink(target) => !is_absolute(target) && stays_inside(0, target),
        EntryKind::File | EntryKind::Directory | EntryKind::Other => true,
    };
    if inside { Ok(()) } else { Err(refuse()) }
}

//! The paths and links of an archive that stay inside it (DLV-3.5), and the paths of a layer of an
//! image (DLV-3.7).

use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;

/// Which links a reader accepts. No link is ever followed nor created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Links {
    /// Only links that stay inside the archive (DLV-3.5).
    Inside,
    /// Every link: a container reads those of a layer from the root of the image (DLV-3.7).
    Any,
}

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

/// Accepts an entry whose path has no `..` and is not absolute, and whose link is one that the
/// reader accepts: with [`Links::Inside`], its target, read from where the link is, stays inside.
pub(crate) fn check(entry: &Entry, links: Links) -> Result<(), ArchiveError> {
    let path = entry.path();
    let safe_path = !is_absolute(path) && components(path).all(|component| component != "..");
    let safe_link = links == Links::Any || link_stays_inside(entry);
    if safe_path && safe_link {
        Ok(())
    } else {
        Err(ArchiveError::Unsafe(path.to_owned()))
    }
}

fn link_stays_inside(entry: &Entry) -> bool {
    let directory_depth = components(entry.path()).count().saturating_sub(1);
    match entry.kind() {
        EntryKind::SymbolicLink(target) => !is_absolute(target) && stays_inside(directory_depth, target),
        EntryKind::HardLink(target) => !is_absolute(target) && stays_inside(0, target),
        EntryKind::File | EntryKind::Directory | EntryKind::Other => true,
    }
}

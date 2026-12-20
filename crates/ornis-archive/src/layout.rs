//! The layout of an archive (DLV-3.5): its files at its root, without an enclosing directory,
//! with the license of the module and the notices of the third-party components.

use crate::entry::{Entry, EntryKind};
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};

/// Whether every entry of the archive is inside one top-level directory, such as `ceyx-0.2.0/`,
/// instead of at the root. An empty archive has none.
pub fn has_enclosing_directory(entries: &[Entry]) -> bool {
    let mut top_level = None;
    for entry in entries {
        let path = entry.normalized_path();
        let mut components = path.split('/');
        let first = components.next().unwrap_or_default();
        let nested = components.next().is_some();
        if first.is_empty() {
            continue;
        }
        if !nested && !matches!(entry.kind(), EntryKind::Directory) {
            return false;
        }
        match top_level {
            None => top_level = Some(first.to_owned()),
            Some(ref name) if name == first => {}
            Some(_) => return false,
        }
    }
    top_level.is_some()
}

/// The path of the license of the module in an archive (DLV-3.5).
pub const LICENSE_PATH: &str = "LICENSE";

/// The path of the notices of the third-party components in an archive (DLV-3.5).
pub const NOTICES_PATH: &str = "NOTICES";

/// Whether the archive holds a regular file at this path of its root, with exactly this name.
pub fn has_root_file(entries: &[Entry], path: &str) -> bool {
    entries
        .iter()
        .any(|entry| matches!(entry.kind(), EntryKind::File) && entry.normalized_path() == path)
}

/// One `ORN_DLV_ARCHIVE_LAYOUT` for the archive when its entries are inside an enclosing
/// directory, or when it lacks the regular file `LICENSE` or `NOTICES` at its root (DLV-3.5).
pub fn layout_findings(archive: &ReleaseFileName, entries: &[Entry]) -> Vec<Finding> {
    let misplaced = has_enclosing_directory(entries)
        || !has_root_file(entries, LICENSE_PATH)
        || !has_root_file(entries, NOTICES_PATH);
    if misplaced {
        vec![Finding::new(Code::ArchiveLayout, Rule::DLV_3_5, archive.clone())]
    } else {
        Vec::new()
    }
}

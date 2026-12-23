//! One file for each path of an archive (DLV-3.10): the systems that install it do not agree
//! on which of two entries of one path stays, nor on where one under a link goes.

use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;

/// What parts the components of a key. No path has it, and it comes before any other character,
/// so that what is under a folder follows the folder in the order of the keys.
const SEPARATOR: char = '\0';

/// The path without the difference between upper and lower case, the same for every path that
/// some system takes for this one.
fn key(entry: &Entry) -> String {
    let mut key = String::with_capacity(entry.path().len());
    let components = entry.path().split('/');
    for component in components.filter(|component| !component.is_empty() && *component != ".") {
        if !key.is_empty() {
            key.push(SEPARATOR);
        }
        let upper = component.chars().flat_map(char::to_uppercase);
        key.extend(upper.flat_map(char::to_lowercase));
    }
    key
}

/// Refuses the entries of an archive when a path is given twice, also in another letter case,
/// when one passes through a link of the archive, or when one has `\`.
pub(crate) fn check(entries: &[Entry]) -> Result<(), ArchiveError> {
    let mut keys: Vec<(String, bool)> = entries
        .iter()
        .map(|entry| {
            let is_link = matches!(entry.kind(), EntryKind::SymbolicLink(_) | EntryKind::HardLink(_));
            (key(entry), is_link)
        })
        .collect();
    keys.sort_unstable();
    let clash = keys.windows(2).any(|pair| match pair {
        [(first, is_link), (next, _)] => next
            .strip_prefix(first.as_str())
            .is_some_and(|rest| rest.is_empty() || (*is_link && rest.starts_with(SEPARATOR))),
        _ => false,
    });
    if clash || entries.iter().any(|entry| entry.path().contains(['\\', SEPARATOR])) {
        return Err(ArchiveError::Ambiguous);
    }
    Ok(())
}

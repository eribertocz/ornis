//! The names that an archive may hold (DLV-3.11): those that every system it is installed on
//! writes alike.

use crate::entry::{Entry, EntryKind};
use crate::error::ArchiveError;

/// The characters of a name besides the letters and the digits of ASCII. Not `~`, with which
/// Windows writes short names.
const SIGNS: &[u8] = b" ._-+@(),=";

/// The names that Windows reserves for a device, alone or before a full stop. Those of a port are
/// followed by a digit from 1 to 9.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
const PORTS: [&str; 2] = ["COM", "LPT"];

/// Whether Windows takes a name for a device: what counts is what comes before its first full
/// stop, without the spaces at the end.
fn is_device(name: &str) -> bool {
    let name = name.split('.').next().unwrap_or_default().trim_end_matches(' ');
    let is = |device: &&str| name.eq_ignore_ascii_case(device);
    let is_port = name.split_at_checked(3).is_some_and(|(port, number)| {
        PORTS.iter().any(|name| port.eq_ignore_ascii_case(name)) && matches!(number.as_bytes(), [b'1'..=b'9'])
    });
    DEVICES.iter().any(is) || is_port
}

fn is_accepted(name: &str) -> bool {
    let has_its_characters = name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || SIGNS.contains(&byte));
    has_its_characters && !name.ends_with([' ', '.']) && !is_device(name)
}

/// Refuses an entry when a part of its path is not a name that an archive may hold. The parts
/// that are empty or `.`, as in `./LICENSE`, name nothing; only a folder may have no other.
pub(crate) fn check(entry: &Entry) -> Result<(), ArchiveError> {
    let mut parts = entry
        .path()
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        .peekable();
    let is_named = parts.peek().is_some() || matches!(entry.kind(), EntryKind::Directory);
    if is_named && parts.all(is_accepted) {
        Ok(())
    } else {
        Err(ArchiveError::Ambiguous)
    }
}

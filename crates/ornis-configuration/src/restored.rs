//! The configuration after a restore over an installation (BKP-5.11): that of the backup, but for the parts that say where this
//! computer is and where its copies go.

use crate::problem::ConfigurationError;
use crate::schema::Configuration;
use toml_edit::{DocumentMut, Item};

/// The parts that stay as they are now.
pub const OF_THIS_COMPUTER: [&str; 3] = ["address", "backup", "seals"];

pub(crate) fn read(bytes: &[u8]) -> Result<DocumentMut, ConfigurationError> {
    // A file with a problem is not taken in part.
    Configuration::parse(bytes)?;
    let text = std::str::from_utf8(bytes).map_err(|_| ConfigurationError::Unreadable)?;
    text.parse().map_err(|_| ConfigurationError::Unreadable)
}

/// The file of the backup, `backup`, with the parts of this computer of the file of now, `now`. The rest is byte for byte that of
/// the backup, its comments too. The same again changes nothing.
pub fn restored(backup: &[u8], now: &[u8]) -> Result<Vec<u8>, ConfigurationError> {
    let (mut restored, mut now) = (read(backup)?, read(now)?);
    // A table that is new here comes after those of the backup, in the order that it had.
    let last = restored.iter().filter_map(|(_, item)| last_position(item)).max();
    for part in OF_THIS_COMPUTER {
        restored.remove(part);
        if let Some((key, mut item)) = now.remove_entry(part) {
            move_after(&mut item, last.map_or(0, |last| last + 1));
            restored.insert_formatted(&key, item);
        }
    }
    let restored = restored.to_string().into_bytes();
    Configuration::parse(&restored)?;
    Ok(restored)
}

/// The position in its file of the last table of `item`.
fn last_position(item: &Item) -> Option<isize> {
    let table = item.as_table()?;
    let inside = table.iter().filter_map(|(_, item)| last_position(item)).max();
    table.position().max(inside)
}

/// Move the tables of `item` after those that end before `first`.
fn move_after(item: &mut Item, first: isize) {
    if let Some(table) = item.as_table_mut() {
        if let Some(position) = table.position() {
            table.set_position(Some(first + position));
        }
        table.iter_mut().for_each(|(_, item)| move_after(item, first));
    }
}

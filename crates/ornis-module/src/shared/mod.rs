//! A configuration of two (DLV-6.11): the file that a module writes too, where `ornis` changes only its own keys.
//!
//! The text is never written again from what was read, because that would change line ends, spaces and the order of keys.
//! The parser says where each thing is, and every small part of the text that has to change and touches no other is replaced
//! at once. Then the text is read again, so that no change ever counts on a place that another one moved, until every key has
//! its value.

mod change;
mod edit;
mod place;
mod text;

use crate::keys::Keys;
use edit::Changes;
use std::fmt;
use toml_edit::Document;

/// The most parts of one file that change: many times the keys that `ornis` has. A module that fills the file with entries
/// under those keys does not keep `ornis` busy.
const MOST_CHANGES: usize = 100;
/// The most readings of one file, which are what takes time in a large one: a few for each table inside another of the keys of
/// `ornis`, however many parts change.
const MOST_READINGS: usize = 16;

/// Why the keys of `ornis` cannot be put in the file of a module, which is left as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMerged {
    /// The file is not valid TOML.
    NotToml,
    /// The module wrote so much under the keys of `ornis`, or in such a form, that they cannot be put right.
    TooManyChanges,
}

impl fmt::Display for NotMerged {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotToml => "the file is not valid TOML",
            Self::TooManyChanges => "the keys of ornis cannot be put right in the file",
        })
    }
}

impl std::error::Error for NotMerged {}

/// The content of `text`, with where each thing is; `None` when it is not valid TOML. The other parser says that first: the
/// one that knows the places goes on reading after a mistake, and its fuzz target found a version that ended the program there.
fn parsed(text: &str) -> Option<Document<&str>> {
    let _valid: toml::Table = text.trim_start_matches(text::MARK).parse().ok()?;
    Document::parse(text).ok()
}

/// `text` with `keys`, and every other key, comment and line as it was, byte for byte; `None` when they all have their values
/// already.
pub(crate) fn merged(text: &str, keys: &Keys) -> Result<Option<String>, NotMerged> {
    let mut current = text.to_owned();
    let mut left = MOST_CHANGES;
    for reading in 0..MOST_READINGS {
        let document = parsed(&current).ok_or(match reading {
            0 => NotMerged::NotToml,
            // Something that was there cannot stand beside a key of `ornis`.
            _ => NotMerged::TooManyChanges,
        })?;
        // One more than may be made, so that too many are seen.
        let mut changes = Changes::new(left + 1);
        change::find(&current, document.as_table(), keys, &mut changes);
        if changes.is_empty() {
            return Ok((reading > 0).then_some(current));
        }
        let (changed, count) = changes.applied(&current).ok_or(NotMerged::TooManyChanges)?;
        left = left.checked_sub(count).ok_or(NotMerged::TooManyChanges)?;
        drop(document);
        current = changed;
    }
    Err(NotMerged::TooManyChanges)
}

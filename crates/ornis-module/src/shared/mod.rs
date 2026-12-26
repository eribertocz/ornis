//! A configuration of two (DLV-6.11): the file that a module writes too, where `ornis` changes only its own keys.
//!
//! The text is never written again from what was read, because that would change line ends, spaces and the order of keys.
//! The parser says where each thing is, and one small part of the text after another is replaced, until every key has its
//! value. The text is read again after each part, so that no change ever counts on a place that another one moved.

mod change;
mod place;
mod text;

use crate::keys::Keys;
use std::fmt;
use toml_edit::Document;

/// The most parts of one file that change: many times the keys that `ornis` has. A module that fills the file with entries
/// under those keys does not keep `ornis` busy.
const MOST_CHANGES: usize = 100;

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
    for changes in 0..=MOST_CHANGES {
        let document = parsed(&current).ok_or(match changes {
            0 => NotMerged::NotToml,
            // Something that was there cannot stand beside a key of `ornis`.
            _ => NotMerged::TooManyChanges,
        })?;
        let Some(change) = change::next(&current, document.as_table(), keys) else {
            return Ok((changes > 0).then_some(current));
        };
        drop(document);
        let is_there = current.get(change.range.clone()).is_some();
        if !is_there {
            return Err(NotMerged::TooManyChanges);
        }
        current.replace_range(change.range, &change.text);
    }
    Err(NotMerged::TooManyChanges)
}

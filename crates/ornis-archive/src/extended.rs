//! What the extended headers of a tar archive say of the entry that follows them: its long path,
//! its long target and its size, each given once (DLV-3.9).

use crate::error::ArchiveError;
use crate::headers::HeaderKind;
use crate::limits::{Limit, Limits};

/// The records of the POSIX form that describe a sparse file, by the start of their names.
const SPARSE: [&[u8]; 2] = [b"GNU.sparse", b"SCHILY.realsize"];

/// What the extended headers read so far say of the next entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Extended {
    /// Its path.
    pub(crate) path: Option<Vec<u8>>,
    /// The target of its link.
    pub(crate) target: Option<Vec<u8>>,
    /// Its size.
    pub(crate) size: Option<u64>,
    /// Whether a header of the POSIX form was read.
    records: bool,
}

/// One record of the POSIX form: `<length> <name>=<value>` and a line feed.
struct Record<'a> {
    name: &'a [u8],
    value: &'a [u8],
}

/// The first record of a text and what follows it.
fn record(text: &[u8]) -> Option<(Record<'_>, &[u8])> {
    let space = text.iter().position(|byte| *byte == b' ')?;
    let length = usize::try_from(decimal(text.get(..space)?)?).ok()?;
    let (record, rest) = text.split_at_checked(length)?;
    let record = record.get(space.checked_add(1)?..)?.strip_suffix(b"\n")?;
    let equals = record.iter().position(|byte| *byte == b'=')?;
    let (name, value) = record.split_at_checked(equals)?;
    let value = value.get(1..)?;
    (!name.is_empty()).then_some((Record { name, value }, rest))
}

fn decimal(digits: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(digits).ok()?;
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// Gives a value that nothing has given before, not empty and without a zero byte.
fn give(place: &mut Option<Vec<u8>>, value: &[u8]) -> Result<(), ArchiveError> {
    if place.is_some() || value.is_empty() || value.contains(&0) {
        return Err(ArchiveError::Ambiguous);
    }
    *place = Some(value.to_vec());
    Ok(())
}

fn within(value: &[u8], longest: u64, limit: Limit) -> Result<(), ArchiveError> {
    if u64::try_from(value.len()).unwrap_or(u64::MAX) > longest {
        Err(limit.into())
    } else {
        Ok(())
    }
}

/// The text of a GNU extended header, which ends with a zero byte.
fn without_end(text: &[u8]) -> &[u8] {
    let end = text
        .iter()
        .rposition(|byte| *byte != 0)
        .map_or(0, |last| last.saturating_add(1));
    text.get(..end).unwrap_or_default()
}

impl Extended {
    /// Whether nothing has been read for the next entry.
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Adds the content of an extended header.
    pub(crate) fn add(&mut self, kind: HeaderKind, content: &[u8], limits: Limits) -> Result<(), ArchiveError> {
        match kind {
            HeaderKind::LongPath => self.give_path(without_end(content), limits),
            HeaderKind::LongTarget => self.give_target(without_end(content), limits),
            // A second header hides the first one from some readers.
            HeaderKind::Records if !self.records => {
                self.records = true;
                self.add_records(content, limits)
            }
            // The entry that follows a global header is not the one the others describe for
            // some readers.
            HeaderKind::GlobalRecords if self.is_empty() => {
                let mut global = Self::default();
                global.add_records(content, limits)?;
                if global.is_empty() {
                    Ok(())
                } else {
                    Err(ArchiveError::Ambiguous)
                }
            }
            _ => Err(ArchiveError::Ambiguous),
        }
    }

    fn give_path(&mut self, path: &[u8], limits: Limits) -> Result<(), ArchiveError> {
        within(path, limits.path_bytes(), Limit::PathLength)?;
        give(&mut self.path, path)
    }

    fn give_target(&mut self, target: &[u8], limits: Limits) -> Result<(), ArchiveError> {
        within(target, limits.link_bytes(), Limit::LinkLength)?;
        give(&mut self.target, target)
    }

    fn add_records(&mut self, mut text: &[u8], limits: Limits) -> Result<(), ArchiveError> {
        while !text.is_empty() {
            let (Record { name, value }, rest) = record(text).ok_or(ArchiveError::Ambiguous)?;
            match name {
                b"path" => self.give_path(value, limits)?,
                b"linkpath" => self.give_target(value, limits)?,
                b"size" if self.size.is_none() => {
                    self.size = Some(decimal(value).ok_or(ArchiveError::Ambiguous)?);
                }
                b"size" => return Err(ArchiveError::Ambiguous),
                _ if SPARSE.iter().any(|sparse| name.starts_with(sparse)) => {
                    return Err(ArchiveError::Ambiguous);
                }
                _ => {}
            }
            text = rest;
        }
        Ok(())
    }
}

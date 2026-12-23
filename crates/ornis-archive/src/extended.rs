//! What the extended headers of a tar archive say of the entry that follows them: its long path,
//! its long target and its size, in the one form that every reader understands alike (DLV-3.9).

use crate::error::ArchiveError;
use crate::headers::HeaderKind;
use crate::limits::{Limit, Limits};

/// The records of the POSIX form that change nothing of what an entry is for any reader.
const HARMLESS: [&[u8]; 13] = [
    b"uid",
    b"gid",
    b"uname",
    b"gname",
    b"mtime",
    b"atime",
    b"ctime",
    b"SCHILY.dev",
    b"SCHILY.ino",
    b"SCHILY.nlink",
    b"SCHILY.fflags",
    b"LIBARCHIVE.creationtime",
    b"SCHILY.xattr.security.capability",
];

/// What the extended headers read so far say of the next entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Extended {
    /// Its path.
    pub(crate) path: Option<Vec<u8>>,
    /// The target of its link.
    pub(crate) target: Option<Vec<u8>>,
    /// Its size.
    pub(crate) size: Option<u64>,
    /// Whether a header of the POSIX form was read, which is then the only one.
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
    let digits = text.get(..space)?;
    if digits.first() == Some(&b'0') {
        return None;
    }
    let length = usize::try_from(decimal(digits)?).ok()?;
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

/// The text of a GNU extended header, without the one zero byte that ends it.
fn without_end(text: &[u8]) -> &[u8] {
    text.strip_suffix(b"\0").unwrap_or(text)
}

impl Extended {
    /// Whether nothing has been read for the next entry.
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Adds the content of an extended header.
    pub(crate) fn add(&mut self, kind: HeaderKind, content: &[u8], limits: Limits) -> Result<(), ArchiveError> {
        match kind {
            HeaderKind::LongPath if !self.records => self.give_path(without_end(content), limits),
            HeaderKind::LongTarget if !self.records => self.give_target(without_end(content), limits),
            HeaderKind::Records if self.is_empty() => {
                self.records = true;
                self.add_records(content, limits)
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
        let mut seen: Vec<&[u8]> = Vec::new();
        while !text.is_empty() {
            let (Record { name, value }, rest) = record(text).ok_or(ArchiveError::Ambiguous)?;
            match name {
                b"path" => self.give_path(value, limits)?,
                b"linkpath" => self.give_target(value, limits)?,
                b"size" if self.size.is_none() => {
                    self.size = Some(decimal(value).ok_or(ArchiveError::Ambiguous)?);
                }
                _ if HARMLESS.contains(&name) && !seen.contains(&name) => seen.push(name),
                _ => return Err(ArchiveError::Ambiguous),
            }
            text = rest;
        }
        Ok(())
    }
}

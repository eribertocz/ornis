//! The headers of a tar archive, accepted only when every reader understands them alike
//! (DLV-3.9).

use crate::error::ArchiveError;
use std::io;

/// The size of a header, and what the content of an entry is padded to.
pub(crate) const BLOCK: usize = 512;

/// The magic and the version of a POSIX header: `ustar`, a zero byte, `00`.
const POSIX: &[u8] = b"ustar\x0000";
/// The magic and the version of a GNU header: `ustar`, two spaces, a zero byte.
const GNU: &[u8] = b"ustar  \0";

/// What a header describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeaderKind {
    /// A regular file.
    File,
    /// A hard link.
    HardLink,
    /// A symbolic link.
    SymbolicLink,
    /// A folder.
    Directory,
    /// A device or a pipe.
    Device,
    /// The long path of the entry that follows, in the GNU form.
    LongPath,
    /// The long target of the entry that follows, in the GNU form.
    LongTarget,
    /// The records of the entry that follows, in the POSIX form.
    Records,
    /// Records for every entry that follows, in the POSIX form.
    GlobalRecords,
}

/// One header, with the path and the target it holds itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) kind: HeaderKind,
    pub(crate) path: Vec<u8>,
    pub(crate) target: Vec<u8>,
    pub(crate) size: u64,
}

/// A part of the header, empty when out of it.
fn field(block: &[u8; BLOCK], start: usize, length: usize) -> &[u8] {
    block.get(start..start.saturating_add(length)).unwrap_or_default()
}

/// The text of a field, up to its first zero byte.
fn text(field: &[u8]) -> &[u8] {
    field.split(|byte| *byte == 0).next().unwrap_or_default()
}

/// The number of a field: at least one octal digit, after spaces, with only spaces and zero bytes after
/// them; or, with the first bit set, a binary one. `None` when it is neither.
fn number(field: &[u8]) -> Option<u64> {
    if field.first() == Some(&0x80) {
        return field.iter().skip(1).try_fold(0_u64, |value, byte| {
            value.checked_mul(256)?.checked_add(u64::from(*byte))
        });
    }
    let digits = field.trim_ascii_start();
    let end = digits
        .iter()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(digits.len());
    let (digits, rest) = digits.split_at(end);
    if digits.is_empty() || rest.iter().any(|byte| !matches!(byte, b' ' | 0)) {
        return None;
    }
    digits.iter().try_fold(0_u64, |value, digit| {
        let digit = digit.checked_sub(b'0').filter(|digit| *digit < 8)?;
        value.checked_mul(8)?.checked_add(u64::from(digit))
    })
}

/// Whether the checksum is that of the header, its bytes added with or without a sign.
fn has_its_checksum(block: &[u8; BLOCK]) -> bool {
    let bytes = || {
        block
            .iter()
            .enumerate()
            .map(|(index, byte)| if (148..156).contains(&index) { b' ' } else { *byte })
    };
    let unsigned: i64 = bytes().map(i64::from).sum();
    let signed: i64 = bytes().map(|byte| i64::from(byte.cast_signed())).sum();
    let written = number(field(block, 148, 8)).and_then(|sum| i64::try_from(sum).ok());
    written.is_some_and(|sum| sum == unsigned || sum == signed)
}

/// Whether every reader finds the same path in a header of these forms: some read the end of a
/// POSIX header as another form of it, and the times of a GNU one as the start of its path.
fn has_one_path(block: &[u8; BLOCK], posix: bool) -> bool {
    if posix {
        return field(block, 500, 12).iter().all(|byte| *byte == 0);
    }
    [field(block, 345, 12), field(block, 357, 12)]
        .iter()
        .all(|time| time.first() == Some(&0) || number(time).is_some())
}

fn kind(byte: u8) -> Option<HeaderKind> {
    Some(match byte {
        0 | b'0' | b'7' => HeaderKind::File,
        b'1' => HeaderKind::HardLink,
        b'2' => HeaderKind::SymbolicLink,
        b'3' | b'4' | b'6' => HeaderKind::Device,
        b'5' => HeaderKind::Directory,
        b'L' => HeaderKind::LongPath,
        b'K' => HeaderKind::LongTarget,
        b'x' => HeaderKind::Records,
        b'g' => HeaderKind::GlobalRecords,
        _ => return None,
    })
}

impl Header {
    /// The header of this block. A block without its checksum is not a header, so the archive
    /// cannot be read; one that readers understand in more than one way is refused.
    pub(crate) fn parse(block: &[u8; BLOCK]) -> Result<Self, ArchiveError> {
        if !has_its_checksum(block) {
            return Err(io::Error::from(io::ErrorKind::InvalidData).into());
        }
        let magic = field(block, 257, 8);
        let posix = magic == POSIX;
        if !(posix || magic == GNU) || !has_one_path(block, posix) {
            return Err(ArchiveError::Ambiguous);
        }
        let kind = block.get(156).copied().and_then(kind).ok_or(ArchiveError::Ambiguous)?;
        let size = number(field(block, 124, 12)).ok_or(ArchiveError::Ambiguous)?;
        let mut path = if posix {
            text(field(block, 345, 155)).to_vec()
        } else {
            Vec::new()
        };
        if !path.is_empty() {
            path.push(b'/');
        }
        path.extend_from_slice(text(field(block, 0, 100)));
        Ok(Self {
            kind,
            path,
            target: text(field(block, 157, 100)).to_vec(),
            size,
        })
    }
}

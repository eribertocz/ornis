//! The headers of a tar archive, accepted only in the one form that every reader understands
//! alike (DLV-3.9).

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
}

/// One header, with the path and the target it holds itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) kind: HeaderKind,
    pub(crate) path: Vec<u8>,
    pub(crate) target: Vec<u8>,
    pub(crate) size: u64,
}

/// Whether this type, the old one of a regular file, comes with the name of a folder, for which
/// some readers take it even when an extended header gives another name.
fn is_file_and_folder(kind: u8, name: &[u8]) -> bool {
    kind == 0 && name.ends_with(b"/")
}

/// A part of the header, empty when out of it.
fn field(block: &[u8; BLOCK], start: usize, length: usize) -> &[u8] {
    block.get(start..start.saturating_add(length)).unwrap_or_default()
}

/// The text of a field, which only zero bytes follow. `None` when there is anything after one.
fn text(field: &[u8]) -> Option<&[u8]> {
    let end = field.iter().position(|byte| *byte == 0).unwrap_or(field.len());
    let (text, rest) = field.split_at(end);
    is_empty(rest).then_some(text)
}

fn is_empty(field: &[u8]) -> bool {
    field.iter().all(|byte| *byte == 0)
}

/// The number of a field: octal digits, with only spaces before them and only spaces and zero
/// bytes after. A field of zero bytes is zero. `None` when it is anything else.
fn octal(field: &[u8]) -> Option<u64> {
    if is_empty(field) {
        return Some(0);
    }
    let start = field.iter().position(|byte| *byte != b' ')?;
    let digits = field.get(start..)?;
    let end = digits
        .iter()
        .position(|byte| !matches!(byte, b'0'..=b'7'))
        .unwrap_or(digits.len());
    let (digits, rest) = digits.split_at(end);
    if digits.is_empty() || rest.iter().any(|byte| !matches!(byte, b' ' | 0)) {
        return None;
    }
    digits.iter().try_fold(0_u64, |value, digit| {
        value.checked_mul(8)?.checked_add(u64::from(digit.checked_sub(b'0')?))
    })
}

/// The number of a field that may also be a positive one in base 256, marked by its first bit.
fn number(field: &[u8]) -> Option<u64> {
    if field.first() != Some(&0x80) {
        return octal(field);
    }
    field.iter().skip(1).try_fold(0_u64, |value, byte| {
        value.checked_mul(256)?.checked_add(u64::from(*byte))
    })
}

/// The sum of the bytes of a header, as unsigned and as signed ones, with spaces in the place of
/// the checksum itself.
fn sums(block: &[u8; BLOCK]) -> [i64; 2] {
    let bytes = || {
        block
            .iter()
            .enumerate()
            .map(|(index, byte)| if (148..156).contains(&index) { b' ' } else { *byte })
    };
    let unsigned = bytes().map(i64::from).sum();
    let signed = bytes().map(|byte| i64::from(byte.cast_signed())).sum();
    [unsigned, signed]
}

/// Whether the checksum of a header is the sum of its bytes, as unsigned or as signed ones.
fn checksums(block: &[u8; BLOCK]) -> (bool, bool) {
    let written = octal(field(block, 148, 8)).and_then(|sum| i64::try_from(sum).ok());
    let [unsigned, signed] = sums(block);
    (written == Some(unsigned), written == Some(signed))
}

/// Whether some reader takes these bytes for the header of a tar, of any form: those that read a
/// checksum with least care skip the blanks before its digits, and stop at the first other byte.
pub(crate) fn has_any_checksum(block: &[u8; BLOCK]) -> bool {
    let checksum = field(block, 148, 8);
    let digits = checksum
        .trim_ascii_start()
        .iter()
        .take_while(|byte| matches!(byte, b'0'..=b'7'));
    let written = digits.fold(0, |value: i64, digit| {
        value.saturating_mul(8).saturating_add(i64::from(digit & 7))
    });
    let binary = number(checksum).and_then(|sum| i64::try_from(sum).ok());
    sums(block).iter().any(|sum| *sum == written || Some(*sum) == binary)
}

/// Whether every number of the header but its size and its checksum can be read: the mode and the
/// device in octal digits, and the owner, the group and the time also in base 256.
fn has_its_numbers(block: &[u8; BLOCK]) -> bool {
    let digits = [(100, 8), (329, 8), (337, 8)];
    let numbers = [(108, 8), (116, 8), (136, 12)];
    digits
        .iter()
        .all(|(start, length)| octal(field(block, *start, *length)).is_some())
        && numbers
            .iter()
            .all(|(start, length)| number(field(block, *start, *length)).is_some())
}

fn kind(byte: u8) -> Option<HeaderKind> {
    Some(match byte {
        0 | b'0' => HeaderKind::File,
        b'1' => HeaderKind::HardLink,
        b'2' => HeaderKind::SymbolicLink,
        b'3' | b'4' | b'6' => HeaderKind::Device,
        b'5' => HeaderKind::Directory,
        b'L' => HeaderKind::LongPath,
        b'K' => HeaderKind::LongTarget,
        b'x' => HeaderKind::Records,
        _ => return None,
    })
}

impl Header {
    /// The header of this block. A block without a checksum is not a header, so what starts with
    /// it is not a tar; a header of another form is refused.
    pub(crate) fn parse(block: &[u8; BLOCK]) -> Result<Self, ArchiveError> {
        match checksums(block) {
            (true, _) => Self::of(block).ok_or(ArchiveError::Ambiguous),
            (false, true) => Err(ArchiveError::Ambiguous),
            (false, false) => Err(io::Error::from(io::ErrorKind::InvalidData).into()),
        }
    }

    fn of(block: &[u8; BLOCK]) -> Option<Self> {
        let magic = field(block, 257, 8);
        // What follows the device numbers is the folder of a POSIX header, and in a GNU one
        // nothing that every reader understands alike.
        let folder = if magic == POSIX && is_empty(field(block, 500, 12)) {
            text(field(block, 345, 155))?
        } else if magic == GNU && is_empty(field(block, 345, 167)) {
            &[]
        } else {
            return None;
        };
        if !has_its_numbers(block) {
            return None;
        }
        let name = text(field(block, 0, 100))?;
        let byte = *block.get(156)?;
        if is_file_and_folder(byte, name) {
            return None;
        }
        let path = if folder.is_empty() {
            name.to_vec()
        } else {
            [folder, name].join(&b'/')
        };
        Some(Self {
            kind: kind(byte)?,
            path,
            target: text(field(block, 157, 100))?.to_vec(),
            size: number(field(block, 124, 12))?,
        })
    }
}

//! The one form of the tar of a backup (BKP-2.1): that of POSIX, with a record of its extended form for a path or a
//! size that the plain header does not hold. A reader builds again the header of what it read and compares every byte, so
//! no archive has two readings (as DLV-3.9 asks of the archives of a module).

use crate::error::BackupError;
use crate::instant::BackupInstant;
use crate::names::{COMPONENT_LIMIT, PATH_LIMIT};
use std::io::Read;

/// The size of a header and of every step of the content.
pub(crate) const BLOCK: usize = 512;
/// The most bytes of a path in the plain header.
const PLAIN_PATH: usize = 100;
/// The most bytes that the 11 octal digits of the plain header count.
const PLAIN_BYTES: u64 = 0o777_7777_7777;
/// The name of an extended record.
const EXTENDED: &str = "extended";
/// The most bytes of an extended record: a path and a size, each with its key.
const EXTENDED_LIMIT: u64 = 2 * BLOCK as u64 + (PATH_LIMIT + COMPONENT_LIMIT) as u64;

/// One entry of the tar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The whole path, with that of its part. That of a folder ends in `/`.
    pub path: String,
    /// The size of its content.
    pub bytes: u64,
}

/// `value` in octal at `place` of `header`, with zeros before it and one byte 0 after it.
fn octal(header: &mut [u8; BLOCK], place: std::ops::Range<usize>, value: u64) {
    let width = place.len() - 1;
    let text = format!("{value:0width$o}");
    put(header, place.start, text.as_bytes());
}

fn put(header: &mut [u8; BLOCK], start: usize, bytes: &[u8]) {
    for (place, byte) in header.iter_mut().skip(start).zip(bytes) {
        *place = *byte;
    }
}

/// A plain header.
fn plain(path: &str, bytes: u64, kind: u8, instant: BackupInstant) -> [u8; BLOCK] {
    let mut header = [0; BLOCK];
    put(&mut header, 0, path.as_bytes());
    octal(&mut header, 100..108, if kind == b'5' { 0o700 } else { 0o600 });
    octal(&mut header, 108..116, 0);
    octal(&mut header, 116..124, 0);
    octal(&mut header, 124..136, bytes);
    octal(&mut header, 136..148, instant.seconds().min(PLAIN_BYTES));
    header[156] = kind;
    put(&mut header, 257, b"ustar\x0000");
    octal(&mut header, 329..337, 0);
    octal(&mut header, 337..345, 0);
    // The sum of every byte, with the field of the sum as spaces.
    put(&mut header, 148, b"        ");
    let sum: u64 = header.iter().map(|byte| u64::from(*byte)).sum();
    put(&mut header, 148, format!("{sum:06o}\0 ").as_bytes());
    header
}

/// One line of an extended record: its own length, its key and its value.
fn line(key: &str, value: &str) -> String {
    let rest = key.len() + value.len() + 3;
    let mut length = rest + 1;
    while length != rest + length.to_string().len() {
        length = rest + length.to_string().len();
    }
    format!("{length} {key}={value}\n")
}

/// The bytes after a content of `bytes`, up to the next block.
pub(crate) const fn padding(bytes: u64) -> usize {
    let over = (bytes % BLOCK as u64) as usize;
    if over == 0 { 0 } else { BLOCK - over }
}

impl Entry {
    /// Everything that comes before its content.
    pub(crate) fn header(&self, instant: BackupInstant) -> Vec<u8> {
        let kind = if self.path.ends_with('/') { b'5' } else { b'0' };
        let is_plain_path = self.path.len() < PLAIN_PATH && self.path.is_ascii();
        let mut extended = String::new();
        if !is_plain_path {
            extended += &line("path", &self.path);
        }
        if self.bytes > PLAIN_BYTES {
            extended += &line("size", &self.bytes.to_string());
        }
        let mut header = Vec::with_capacity(BLOCK);
        if !extended.is_empty() {
            let bytes = extended.len() as u64;
            header.extend_from_slice(&plain(EXTENDED, bytes, b'x', instant));
            header.extend_from_slice(extended.as_bytes());
            header.resize(header.len() + padding(bytes), 0);
        }
        let path = if is_plain_path { &self.path } else { EXTENDED };
        let bytes = if self.bytes > PLAIN_BYTES { 0 } else { self.bytes };
        header.extend_from_slice(&plain(path, bytes, kind, instant));
        header
    }
}

/// The value of the octal field `place` of `header`.
fn number(header: &[u8; BLOCK], place: std::ops::Range<usize>) -> Option<u64> {
    let text = std::str::from_utf8(header.get(place)?).ok()?;
    u64::from_str_radix(text.trim_end_matches('\0'), 8).ok()
}

/// The path in the plain `header`.
fn path_of(header: &[u8; BLOCK]) -> Option<String> {
    let end = header.iter().position(|byte| *byte == 0)?;
    String::from_utf8(header.get(..end)?.to_vec()).ok()
}

/// The value of `key`, when `text` begins with its line, which is taken from it.
fn taken<'text>(text: &mut &'text str, key: &str) -> Option<&'text str> {
    let (length, _) = text.split_once(' ')?;
    let (whole, rest) = text.split_at_checked(length.parse().ok()?)?;
    let value = whole.get(length.len() + 1..)?.strip_suffix('\n')?;
    let value = value.strip_prefix(key)?.strip_prefix('=')?;
    *text = rest;
    Some(value)
}

/// Read what comes before the content of the next entry; `None` at the end of the archive, two blocks of zeros. The
/// instant is that of its first entry, which `instant` keeps: every other has the same.
pub(crate) fn next_entry(
    input: &mut dyn Read,
    instant: &mut Option<BackupInstant>,
) -> Result<Option<Entry>, BackupError> {
    let mut block = [0; BLOCK];
    input.read_exact(&mut block)?;
    if block == [0; BLOCK] {
        input.read_exact(&mut block)?;
        return if block == [0; BLOCK] {
            Ok(None)
        } else {
            Err(BackupError::Format)
        };
    }
    let mut whole = block.to_vec();
    let mut extended = None;
    if block[156] == b'x' {
        let bytes = number(&block, 124..136).filter(|bytes| *bytes <= EXTENDED_LIMIT);
        let bytes = bytes.ok_or(BackupError::Format)?;
        let length = usize::try_from(bytes).map_err(|_| BackupError::Format)?;
        let mut content = vec![0; length + padding(bytes)];
        input.read_exact(&mut content)?;
        whole.extend_from_slice(&content);
        content.truncate(length);
        extended = Some(String::from_utf8(content).map_err(|_| BackupError::Format)?);
        input.read_exact(&mut block)?;
        whole.extend_from_slice(&block);
    }
    let entry = entry_of(&block, extended.as_deref()).ok_or(BackupError::Format)?;
    let seconds = number(&block, 136..148).ok_or(BackupError::Format)?;
    let of_this = BackupInstant::of(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds));
    let known = *instant.get_or_insert(of_this);
    // Whatever else the header says is no backup: this one entry has this one form.
    if entry.header(known) == whole {
        Ok(Some(entry))
    } else {
        Err(BackupError::Format)
    }
}

fn entry_of(block: &[u8; BLOCK], extended: Option<&str>) -> Option<Entry> {
    let mut rest = extended.unwrap_or_default();
    let path = taken(&mut rest, "path").map(str::to_owned);
    let bytes = taken(&mut rest, "size").map(|size| size.parse().ok());
    rest.is_empty().then_some(())?;
    Some(Entry {
        path: match path {
            Some(path) => path,
            None => path_of(block)?,
        },
        bytes: match bytes {
            Some(bytes) => bytes?,
            None => number(block, 124..136)?,
        },
    })
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn bkp_2_1_every_header_is_read_as_it_was_written_and_with_one_bit_changed_never_as_it() {
        let instant = BackupInstant::of(UNIX_EPOCH + std::time::Duration::from_secs(1_798_252_200));
        for (path, bytes) in [
            ("ornis/a".to_owned(), 0),
            ("ornis/".to_owned(), 0),
            ("ceyx/ñandú".to_owned(), 7),
            (format!("ceyx/{}", "a".repeat(94)), 1),
            (format!("ceyx/{}", "a".repeat(95)), 1),
            (format!("ceyx/{}/b", ["c"; 1900].join("/")), 512),
            ("mergus/large".to_owned(), PLAIN_BYTES),
            ("mergus/larger".to_owned(), PLAIN_BYTES + 1),
        ] {
            let entry = Entry { path, bytes };
            let written = entry.header(instant);
            assert_eq!(written.len() % BLOCK, 0);
            let read = |bytes: &[u8]| next_entry(&mut { bytes }, &mut Some(instant));
            assert_eq!(read(&written), Ok(Some(entry.clone())));
            for place in 0..written.len() {
                let mut changed = written.clone();
                changed[place] ^= 1;
                assert_ne!(
                    read(&changed),
                    Ok(Some(entry.clone())),
                    "the byte {place} of {}",
                    entry.path
                );
            }
            assert_eq!(read(&written[..written.len() - 1]), Err(BackupError::Format));
        }
    }

    #[test]
    fn bkp_2_1_the_length_of_a_line_counts_its_own_digits() {
        assert_eq!(line("path", "x"), "9 path=x\n");
        assert_eq!(line("path", "xy"), "11 path=xy\n");
        for (digits, length) in [(90, 99), (91, 101)] {
            let line = line("size", &"9".repeat(digits));
            assert_eq!(line.len(), length);
            assert!(line.starts_with(&format!("{length} size=")));
        }
    }
}

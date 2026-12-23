//! The readers of plain tar archives and of the layers of an image (DLV-3.5, DLV-3.7, DLV-3.9,
//! DLV-14.4, DLV-14.11), on any bytes: they never panic, every entry they accept has a relative
//! path without `..`, a layer accepts every archive that is accepted, and another reader finds in
//! an accepted layer the same entries, with the same content, but for the records that this reader
//! cannot divide.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_archive::{ArchiveError, Entry, Limits, Tally, read_layer, read_tar};
use std::io::Read;

/// The size of a header, and what the content of an entry is padded to.
const BLOCK: usize = 512;

/// An entry as each reader sees it: its path, its target and its content.
type Seen = (Vec<u8>, Vec<u8>, Vec<u8>);

fn check(entry: &Entry, content: &mut dyn Read) -> Result<Seen, ArchiveError> {
    assert!(!entry.path().starts_with('/'));
    assert!(!entry.normalized_path().split('/').any(|component| component == ".."));
    let mut bytes = Vec::new();
    content.read_to_end(&mut bytes)?;
    let target = entry.target_bytes().unwrap_or_default().to_vec();
    Ok((entry.path_bytes().to_vec(), target, bytes))
}

/// The entries that the library finds.
fn library(data: &[u8]) -> std::io::Result<Vec<Seen>> {
    let mut seen = Vec::new();
    for entry in tar::Archive::new(data).entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        let is_link = kind.is_symlink() || kind.is_hard_link();
        let target = entry
            .link_name_bytes()
            .filter(|_| is_link)
            .unwrap_or_default()
            .into_owned();
        let path = entry.path_bytes().into_owned();
        let mut content = Vec::new();
        entry.read_to_end(&mut content)?;
        seen.push((path, target, content));
    }
    Ok(seen)
}

/// Whether the value of a record of the POSIX form has a line end, in what comes before the content
/// of an accepted entry: its extended header, if it has one, and its own header.
fn has_line_end_in_a_value(headers: &[u8]) -> bool {
    let (header, content) = headers.split_at(BLOCK);
    let header = tar::Header::from_byte_slice(header);
    if header.entry_type() != tar::EntryType::XHeader {
        return false;
    }
    let size = header.entry_size().expect("the size of an accepted header");
    let mut records = &content[..usize::try_from(size).expect("a size within the input")];
    while !records.is_empty() {
        let digits = records.split(|byte| *byte == b' ').next().unwrap_or_default();
        let length = std::str::from_utf8(digits).expect("digits").parse().expect("a length");
        let (record, others) = records.split_at(length);
        if record[..length - 1].contains(&b'\n') {
            return true;
        }
        records = others;
    }
    false
}

fuzz_target!(|data: &[u8]| {
    let archive = read_tar(data, Limits::DLV_14_11, &mut |entry, content| {
        check(entry, content).map(|_| ())
    });
    let mut seen = Vec::new();
    let mut end = 0;
    let mut is_divided_alike = true;
    let layer = read_layer(data, &mut Tally::new(Limits::DLV_14_11), &mut |entry, content| {
        seen.push(check(entry, content)?);
        let start = usize::try_from(entry.start()).expect("a position within the input");
        let size = usize::try_from(entry.size()).expect("a size within the input");
        is_divided_alike &= !has_line_end_in_a_value(&data[end..start]);
        end = (start + size).next_multiple_of(BLOCK);
        Ok(())
    });
    assert!(archive.is_err() || layer.is_ok());
    // A record ends where its length says (DLV-3.9, point 4), so a value may have a line end: that
    // of `path` or of `SCHILY.xattr.security.capability`, for example. The library divides the
    // records at each line end instead, and misses that one and those after it. Only then it is
    // not compared: other readers give what this crate gives (`tests/other_reader.rs`).
    if layer.is_ok() && is_divided_alike {
        assert_eq!(library(data).expect("the library reads what is accepted"), seen);
    }
});

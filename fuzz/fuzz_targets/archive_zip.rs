//! The reader of zip archives (DLV-3.5, DLV-3.10, DLV-3.11, DLV-14.4, DLV-14.11), on any bytes: it
//! never panics, every entry it accepts has a relative path without `..`, and another reader finds
//! in an accepted archive the same entries, with the same content.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_archive::{Entry, Limits, read_zip};
use std::io::{Cursor, Read};

/// An entry as each reader sees it: its path and its content, which of a link is its target.
type Seen = (Vec<u8>, Vec<u8>);

/// The entries that the library finds.
fn library(data: &[u8]) -> zip::result::ZipResult<Vec<Seen>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(data))?;
    let mut seen = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let mut content = Vec::new();
        file.read_to_end(&mut content)?;
        seen.push((file.name_raw().to_vec(), content));
    }
    Ok(seen)
}

fuzz_target!(|data: &[u8]| {
    let mut seen = Vec::new();
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        assert!(!entry.path().starts_with('/'));
        assert!(!entry.normalized_path().split('/').any(|component| component == ".."));
        let mut bytes = Vec::new();
        content.read_to_end(&mut bytes)?;
        let content = entry.target_bytes().map_or(bytes, <[u8]>::to_vec);
        seen.push((entry.path_bytes().to_vec(), content));
        Ok(())
    };
    if read_zip(Cursor::new(data), Limits::DLV_14_11, &mut visit).is_ok() {
        assert_eq!(library(data).expect("the library reads what is accepted"), seen);
    }
});

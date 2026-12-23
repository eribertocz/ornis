//! The readers of plain tar archives and of the layers of an image (DLV-3.5, DLV-3.7, DLV-3.9,
//! DLV-14.4, DLV-14.11), on any bytes: they never panic, every entry they accept has a relative
//! path without `..`, a layer accepts every archive that is accepted, and another reader finds in
//! an accepted layer the same entries, with the same content.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_archive::{ArchiveError, Entry, Limits, Tally, read_layer, read_tar};
use std::io::Read;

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

/// The entries that the library finds, the global headers left out.
fn library(data: &[u8]) -> std::io::Result<Vec<Seen>> {
    let mut seen = Vec::new();
    for entry in tar::Archive::new(data).entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        if kind.is_pax_global_extensions() {
            continue;
        }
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

fuzz_target!(|data: &[u8]| {
    let archive = read_tar(data, Limits::DLV_14_11, &mut |entry, content| {
        check(entry, content).map(|_| ())
    });
    let mut seen = Vec::new();
    let layer = read_layer(data, &mut Tally::new(Limits::DLV_14_11), &mut |entry, content| {
        seen.push(check(entry, content)?);
        Ok(())
    });
    assert!(archive.is_err() || layer.is_ok());
    if layer.is_ok() {
        assert_eq!(library(data).expect("the library reads what is accepted"), seen);
    }
});

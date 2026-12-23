//! The readers of plain tar archives and of the layers of an image (DLV-3.5, DLV-3.7, DLV-14.4,
//! DLV-14.11), on any bytes: they never panic, every entry they accept has a relative path
//! without `..`, and a layer accepts every archive that is accepted.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_archive::{ArchiveError, Entry, Limits, read_layer, read_tar};
use std::io::Read;

fn check(entry: &Entry, content: &mut dyn Read) -> Result<(), ArchiveError> {
    assert!(!entry.path().starts_with('/'));
    assert!(!entry.normalized_path().split('/').any(|component| component == ".."));
    std::io::copy(content, &mut std::io::sink())?;
    Ok(())
}

fuzz_target!(|data: &[u8]| {
    let archive = read_tar(data, Limits::DLV_14_11, &mut check);
    let layer = read_layer(data, Limits::DLV_14_11, &mut check);
    assert!(archive.is_err() || layer.is_ok());
});

//! The parser of the checksums file (DLV-4.1) and its check against the files of a release, on
//! any bytes: it never panics, and a file it accepts lists its names in byte order.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_findings::ReleaseFileName;
use ornis_release_files::{ChecksumsFile, Sha256, check_checksums};
use std::collections::BTreeMap;

fuzz_target!(|data: &[u8]| {
    if let Ok(file) = ChecksumsFile::parse(data) {
        let names: Vec<&str> = file.lines().iter().map(|line| line.name()).collect();
        assert!(names.windows(2).all(|pair| pair[0].as_bytes() < pair[1].as_bytes()));
    }
    let present: BTreeMap<String, Sha256> = [("ceyx-0.2.0-release.json".to_owned(), Sha256::of(data))].into();
    if let Some(name) = ReleaseFileName::new("ceyx-0.2.0-sha256sums.txt") {
        let _ = check_checksums(&name, data, &present);
    }
});

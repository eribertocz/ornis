//! The reader of gzip-compressed tar archives (DLV-3.5, DLV-14.4, DLV-14.11), on any bytes: it
//! never panics, and every entry it accepts has a relative path without `..`.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_archive::{Entry, Limits, read_tar_gzip};

fuzz_target!(|data: &[u8]| {
    let mut visit = |entry: &Entry, content: &mut dyn std::io::Read| {
        assert!(!entry.path().starts_with('/'));
        assert!(!entry.normalized_path().split('/').any(|component| component == ".."));
        std::io::copy(content, &mut std::io::sink())?;
        Ok(())
    };
    let _ = read_tar_gzip(data, Limits::DLV_14_11, &mut visit);
});

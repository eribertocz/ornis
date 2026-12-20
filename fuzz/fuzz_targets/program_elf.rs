//! The reader of the symbol versions of an ELF program (DLV-2.3), on any bytes: it never
//! panics, and a program it reads has a finding exactly when it needs a version newer than 2.34.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_findings::ReleaseFileName;
use ornis_program_inspection::{GlibcVersion, glibc_findings, needed_glibc};

fuzz_target!(|data: &[u8]| {
    let Some(archive) = ReleaseFileName::new("ceyx-0.2.0-linux-x86-64.tar.gz") else {
        return;
    };
    if let (Ok(needed), Ok(findings)) = (needed_glibc(data), glibc_findings(&archive, data)) {
        let too_new = needed.is_some_and(|version| version > GlibcVersion::NEWEST_ALLOWED);
        assert_eq!(findings.is_empty(), !too_new);
    }
});

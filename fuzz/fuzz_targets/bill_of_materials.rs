//! The reader of a CycloneDX bill of materials (DLV-4.5), on any bytes: it never panics, and a
//! bill it cannot read is always one finding for the whole file.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_bom::{bill_findings, read_bill};
use ornis_findings::ReleaseFileName;
use ornis_release_files::ProgramName;

fuzz_target!(|data: &[u8]| {
    let (Some(file), Some(program)) = (
        ReleaseFileName::new("ceyx-0.2.0-linux-x86-64.cdx.json"),
        ProgramName::parse("ceyx"),
    ) else {
        return;
    };
    let findings = bill_findings(&file, data, &[program]);
    if read_bill(data).is_err() {
        assert_eq!(findings.len(), 1);
        assert!(findings.iter().all(|finding| finding.location().is_none()));
    }
});

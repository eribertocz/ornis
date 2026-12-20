//! The reader of the release sheet (DLV-5), on any bytes: it never panics, and every refusal has
//! at least one finding.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_release_sheet::SheetReader;

fuzz_target!(|data: &[u8]| {
    if let Ok(reader) = SheetReader::new()
        && let Err(findings) = reader.read(data)
    {
        assert!(!findings.is_empty());
    }
});

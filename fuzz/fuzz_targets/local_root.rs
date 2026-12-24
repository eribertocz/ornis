//! The root that the updater receives from `ornis` and checks by itself (PRC-5.2, operation 4): it never panics, and
//! one that is accepted is the same certificate, byte for byte.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_authority::Certificate;
use ornis_names::InstallationName;
use std::time::{Duration, UNIX_EPOCH};

fuzz_target!(|data: &[u8]| {
    let (Ok(text), Ok(office)) = (std::str::from_utf8(data), InstallationName::parse("office")) else {
        return;
    };
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    if let Ok(root) = Certificate::checked_root(text, &office, now) {
        let read = Certificate::from_pem(text).expect("it was read");
        assert_eq!(read.der(), root.der());
        assert!(root.der().windows(11).any(|part| part == b"office root"));
    }
});

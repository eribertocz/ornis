//! The certificate signing request that the issuing helper receives (PRC-5.3): whatever comes, it signs only for
//! a name of NET-4.1 under its installation, and never an authority.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_authority::{AuthorityLifetimes, NewAuthority, create_authority};
use ornis_clock::FixedClock;
use ornis_names::{InstallationName, ServiceName};
use std::sync::LazyLock;

static OFFICE: LazyLock<InstallationName> = LazyLock::new(|| InstallationName::parse("office").expect("a name"));
static AUTHORITY: LazyLock<NewAuthority> = LazyLock::new(|| {
    let clock = FixedClock::at_unix_seconds(1_800_000_000);
    create_authority(&OFFICE, AuthorityLifetimes::INSTALLATION, &clock).expect("made")
});

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let clock = FixedClock::at_unix_seconds(1_800_000_000);
    if let Ok((leaf, _)) = AUTHORITY.intermediate.sign_request(text, &clock) {
        let der = leaf.der();
        let has = |name: &str| der.windows(name.len()).any(|part| part == name.as_bytes());
        // The basic constraint of an authority is never there.
        assert!(!der.windows(5).any(|part| part == [0x30, 0x03, 0x01, 0x01, 0xFF]));
        assert!(ServiceName::all(&OFFICE).iter().any(|name| has(&name.host())));
    }
});

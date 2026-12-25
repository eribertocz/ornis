//! The certificate of a company and that of a public authority, on any bytes (NET-3.6, NET-3.9): the check never panics, and
//! without a key of its own nothing is ever accepted.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_certificates::{Address, Expected, Invalid, KnownRoots, check, fingerprint, installed};
use std::time::{Duration, SystemTime};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let address = Address::parse("ornis.example.com").expect("an address");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let (chain, key) = text.split_once("=====").unwrap_or((text, text));
    for expected in [
        Expected::EveryService(&address),
        Expected::Only("data.ornis.example.com"),
    ] {
        let checked = check(chain, key, expected, &KnownRoots::default(), now).expect("no store fails");
        assert!(checked.is_err(), "no root is trusted");
    }
    let _period = installed(chain, key, Expected::Only("data.ornis.example.com"));
    if let Some(mark) = fingerprint(chain) {
        assert!(mark.len() == 64 && mark.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
    let _mark = ornis_acme::mark_of(chain);
    let _told = Invalid::of_word("certificate-dates", chain, "data.ornis.example.com");
});

//! The suite of every DNS server (ARC-2.2): that in memory, the real client before a server of the tests, and the real
//! client before BIND 9 (`tests/acme/`).
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_issuing_helper::{Checked, DnsError, DnsServer, Permission};

pub const RECORD: &str = "_acme-challenge.data.ornis.example.com";
pub const FIRST: &str = "LPJNul-wow4m6DsqxbninhsWHlwfp0JecwQzYpOLmCQ";
pub const SECOND: &str = "47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU";
/// [`KEY`] in base64, and another key.
pub const GOOD_KEY: &str = "YW4gaW52ZW50ZWQga2V5IG9mIHRoZSB0ZXN0cywgMzI=";
pub const OTHER_KEY: &str = "YW5vdGhlciBrZXkgb2YgdGhlIHRlc3RzLCBub3QgaXQ=";

pub fn permission(server: &str, zone: &str, key: &str) -> Checked {
    let text = |text: &str| text.to_owned();
    let permission = Permission {
        server: text(server),
        zone: text(zone),
        address: text("ornis.example.com"),
        key_name: text("ornis-key"),
        algorithm: text("hmac-sha256"),
        key: key.into(),
    };
    permission.checked().expect("a permission")
}

/// What every [`DnsServer`] does. `others` says what the server itself has.
pub fn suite(dns: &dyn DnsServer, server: &str, others: &dyn Fn() -> Vec<(String, String)>) {
    let good = permission(server, "example.com", GOOD_KEY);
    let before = others();
    assert_eq!(dns.has(&good, RECORD, FIRST), Ok(false));
    for _ in 0..2 {
        assert_eq!(dns.add(&good, RECORD, FIRST), Ok(()), "the same again changes nothing");
    }
    assert_eq!(dns.add(&good, RECORD, SECOND), Ok(()));
    assert_eq!(
        (dns.has(&good, RECORD, FIRST), dns.has(&good, RECORD, SECOND)),
        (Ok(true), Ok(true))
    );
    assert_eq!(others().len(), before.len() + 2);
    // Another key is refused, and nothing changes.
    let stolen = permission(server, "example.com", OTHER_KEY);
    assert_eq!(dns.add(&stolen, RECORD, SECOND), Err(DnsError::Refused));
    assert_eq!(dns.remove(&stolen, RECORD, FIRST), Err(DnsError::Refused));
    assert_eq!(dns.has(&stolen, RECORD, FIRST), Err(DnsError::Refused));
    // One value is deleted, and the other one stays.
    for _ in 0..2 {
        assert_eq!(dns.remove(&good, RECORD, FIRST), Ok(()));
    }
    assert_eq!(
        (dns.has(&good, RECORD, FIRST), dns.has(&good, RECORD, SECOND)),
        (Ok(false), Ok(true))
    );
    assert_eq!(dns.remove(&good, RECORD, SECOND), Ok(()));
    assert_eq!(others(), before, "no other record changed");
}

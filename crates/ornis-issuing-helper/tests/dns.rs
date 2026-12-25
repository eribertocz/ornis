//! The door of the DNS server: one suite for the real client and the one in memory (ARC-2.2), and a server that lies
//! (NET-3.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/server.rs"]
mod server;

use ornis_clock::SystemClock;
use ornis_issuing_helper::{Checked, DnsError, DnsServer, Permission, SignedDns, SimulatedDns};
use ornis_random::SystemRandomness;
use server::{KEY, Manner, Server};
use std::sync::Arc;
use std::time::{Duration, Instant};

const RECORD: &str = "_acme-challenge.data.ornis.example.com";
const FIRST: &str = "LPJNul-wow4m6DsqxbninhsWHlwfp0JecwQzYpOLmCQ";
const SECOND: &str = "47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU";
/// [`KEY`] in base64, and another key.
const GOOD_KEY: &str = "YW4gaW52ZW50ZWQga2V5IG9mIHRoZSB0ZXN0cywgMzI=";
const OTHER_KEY: &str = "YW5vdGhlciBrZXkgb2YgdGhlIHRlc3RzLCBub3QgaXQ=";

fn permission(server: &str, zone: &str, key: &str) -> Checked {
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
fn suite(dns: &dyn DnsServer, server: &str, others: &dyn Fn() -> Vec<(String, String)>) {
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

fn signed() -> SignedDns {
    SignedDns::new(Arc::new(SystemClock), Arc::new(SystemRandomness))
}

#[test]
fn arc_2_2_and_net_3_7_every_door_of_the_dns_server_passes_the_same_suite() {
    let simulated = SimulatedDns::default();
    simulated.accept(KEY);
    simulated.write(RECORD, "of another program");
    suite(&simulated, "192.0.2.53", &|| simulated.records());
    let server = Server::start();
    let dns = signed();
    dns.add(
        &permission(&server.address.to_string(), "example.com", GOOD_KEY),
        RECORD,
        "of another program",
    )
    .expect("written");
    suite(&dns, &server.address.to_string(), &|| server.values());
}

#[test]
fn net_3_7_case_6e_an_answer_without_a_valid_signature_is_a_refusal() {
    let server = Server::start();
    let (dns, good) = (
        signed(),
        permission(&server.address.to_string(), "example.com", GOOD_KEY),
    );
    dns.add(&good, RECORD, FIRST).expect("added");
    for manner in [
        Manner::Unsigned,
        Manner::OtherKey,
        Manner::OtherQuestion,
        Manner::Old,
        Manner::Noise,
    ] {
        server.behave(manner);
        assert_eq!(dns.add(&good, RECORD, SECOND), Err(DnsError::Refused), "{manner:?}");
        assert_eq!(dns.has(&good, RECORD, FIRST), Err(DnsError::Refused), "{manner:?}");
        assert_eq!(dns.remove(&good, RECORD, SECOND), Err(DnsError::Refused), "{manner:?}");
    }
    server.behave(Manner::Cut);
    assert_eq!(dns.has(&good, RECORD, FIRST), Err(DnsError::Unreachable));
    // What a server remembers of another one says nothing of the record.
    server.behave(Manner::NoAuthority);
    assert_eq!(dns.has(&good, RECORD, FIRST), Ok(false));
}

#[test]
fn net_3_7_a_zone_that_the_server_does_not_have_and_one_that_does_not_answer() {
    let server = Server::start();
    let dns = signed();
    let other = permission(&server.address.to_string(), "example.net", GOOD_KEY);
    assert_eq!(dns.add(&other, RECORD, FIRST), Err(DnsError::Refused));
    // A port that nobody listens on, and one that accepts and says nothing.
    let closed = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
    let address = closed.local_addr().expect("an address").to_string();
    let silent = permission(&address, "example.com", GOOD_KEY);
    let start = Instant::now();
    assert_eq!(dns.add(&silent, RECORD, FIRST), Err(DnsError::Unreachable));
    assert!(start.elapsed() < Duration::from_secs(20), "it has a limit of time");
    drop(closed);
    assert_eq!(dns.add(&silent, RECORD, FIRST), Err(DnsError::Unreachable));
}

#[test]
fn net_3_8_and_eng_1_15_the_key_never_leaves_in_a_question() {
    let server = Server::start();
    let good = permission(&server.address.to_string(), "example.com", GOOD_KEY);
    signed().add(&good, RECORD, FIRST).expect("added");
    let questions = server.questions.lock().expect("no panic").concat();
    let is_in = |text: &[u8]| questions.windows(text.len()).any(|window| window == text);
    assert!(is_in(FIRST.as_bytes()) && !is_in(KEY) && !is_in(&GOOD_KEY.as_bytes()[..12]));
}

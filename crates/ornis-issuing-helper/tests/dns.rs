//! The door of the DNS server: one suite for the real client and the one in memory (ARC-2.2), and a server that lies
//! (NET-3.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/server.rs"]
mod server;
#[path = "support/suite.rs"]
mod the_suite;

use ornis_clock::SystemClock;
use ornis_issuing_helper::{DnsError, DnsServer, SignedDns, SimulatedDns, reads_an_answer};
use ornis_random::SystemRandomness;
use server::{KEY, Manner, Server};
use std::sync::Arc;
use std::time::{Duration, Instant};
use the_suite::{FIRST, GOOD_KEY, RECORD, SECOND, permission, suite};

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

#[test]
fn arc_4_3_what_the_fuzz_target_reads_is_what_a_real_answer_goes_through() {
    let corpus = |name: &str| {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fuzz/corpus/dns_answer");
        std::fs::read(format!("{folder}/{name}")).expect("a file of the corpus")
    };
    // Signed with the key of the target as the answer to its question, and the same with one byte changed.
    let whole = corpus("answered.bin");
    assert_eq!(reads_an_answer(&whole), (true, 1));
    let mut changed = whole.clone();
    changed[whole.len() / 2] ^= 1;
    assert!(!reads_an_answer(&changed).0);
    assert_eq!(reads_an_answer(&corpus("one.bin")), (false, 1));
    // Numbers that together are too great, and a signature of 1970: the library would count beyond a number.
    assert!(!reads_an_answer(&corpus("counts.bin")).0);
    assert_eq!(reads_an_answer(&corpus("time-zero.bin")), (false, 1));
}

//! The issuing helper and the client of the authority against real programs: BIND 9 with RFC 2136 and TSIG, and Pebble,
//! which looks at the records of that BIND 9 (NET-3.7, NET-3.8, NET-3.9, NET-3.10; `tests/acme/`). They run in a computer
//! of their own, only on Linux x86-64 and with the rights of an administrator: `just acme`.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-acme/tests/support/suite.rs"]
mod authority_suite;
#[path = "../../../tests/network/computers.rs"]
mod computers;
#[path = "support/suite.rs"]
mod dns_suite;
#[path = "../../../tests/acme/programs.rs"]
mod programs;

use authority_suite::Place;
use dns_suite::{FIRST, GOOD_KEY, OTHER_KEY, RECORD, SECOND, permission};
use ornis_acme::{AcmeAuthority, AcmeClient};
use ornis_certificates::Address;
use ornis_clock::SystemClock;
use ornis_durable::SimulatedDisk;
use ornis_issuing_helper::{DnsError, DnsServer, Domain, Kept, Permission, Refusal, SignedDns};
use ornis_random::{SystemRandomness, TaskIdentifier};
use programs::DNS;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The installation whose challenges are delegated.
const ADDRESS: &str = "ornis.example.org";
const ZONE: &str = "acme.example.net";

fn signed() -> SignedDns {
    SignedDns::new(Arc::new(SystemClock), Arc::new(SystemRandomness))
}

fn delegated(key: &str) -> Permission {
    Permission {
        server: DNS.to_owned(),
        zone: ZONE.to_owned(),
        address: ADDRESS.to_owned(),
        key_name: "ornis-key".to_owned(),
        algorithm: "hmac-sha256".to_owned(),
        key: key.into(),
    }
}

/// The CNAME lines that a person copies to the domain (NET-3.7).
fn delegations() -> String {
    let address = Address::parse(ADDRESS).expect("an address");
    let challenges = address
        .names()
        .map(|name| address.challenge(&name, ZONE).expect("a record"));
    let lines = challenges
        .iter()
        .map(|challenge| challenge.delegation().expect("a line"));
    lines.map(|line| line + "\n").collect()
}

#[test]
#[ignore = "needs BIND 9 and the rights of an administrator: just acme"]
fn real_program_arc_2_2_net_3_7_bind_passes_the_suite_and_keeps_what_others_wrote() {
    let test = "real_program_arc_2_2_net_3_7_bind_passes_the_suite_and_keeps_what_others_wrote";
    let Some(_computers) = computers::alone(test) else {
        return;
    };
    let folder = programs::folder("dns");
    let bind = programs::bind(&folder, GOOD_KEY, "");
    let dns = signed();
    let good = permission(DNS, "example.com", GOOD_KEY);
    let there = || {
        let values = [FIRST, SECOND, "of another program"];
        let found = values
            .into_iter()
            .filter(|value| dns.has(&good, RECORD, value) == Ok(true));
        found
            .map(|value| (RECORD.to_owned(), value.to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(there().len(), 1, "that of another program: {}", bind.said());
    dns_suite::suite(&dns, DNS, &there);
    // A zone where the key may write nothing.
    let closed = permission(DNS, "example.org", GOOD_KEY);
    let record = "_acme-challenge.data.ornis.example.org";
    assert_eq!(
        dns.add(&closed, record, FIRST),
        Err(DnsError::Refused),
        "{}",
        bind.said()
    );
}

#[test]
#[ignore = "needs BIND 9, Pebble and the rights of an administrator: just acme"]
fn real_program_net_3_8_net_3_9_pebble_gives_a_certificate_through_the_delegated_zone_of_bind() {
    let test = "real_program_net_3_8_net_3_9_pebble_gives_a_certificate_through_the_delegated_zone_of_bind";
    let Some(_computers) = computers::alone(test) else {
        return;
    };
    let folder = programs::folder("order");
    let bind = programs::bind(&folder, GOOD_KEY, &delegations());
    let pebble = programs::pebble(&folder, Some(DNS));
    let kept = Kept::new(Arc::new(SimulatedDisk::new()));
    let mut domain = Domain::new(
        kept,
        Arc::new(signed()),
        Arc::new(SystemRandomness),
        Arc::new(SystemClock),
    );
    let task = || TaskIdentifier::draw(&SystemRandomness).expect("a task");
    let refused = domain.permit(task(), &delegated(OTHER_KEY));
    assert_eq!(refused, Err(Refusal::Dns(DnsError::Refused)), "{}", bind.said());
    domain
        .permit(task(), &delegated(GOOD_KEY))
        .expect("the server takes the key");

    let (domain, published) = (Mutex::new(domain), Mutex::new(Vec::new()));
    let publish = |name: &str, value: &str| {
        let mut domain = domain.lock().expect("no panic");
        domain.add(name, value).expect("the server takes the record");
        assert_eq!(domain.has(name, value), Ok(true), "the server itself answers it");
        published
            .lock()
            .expect("no panic")
            .push((name.to_owned(), value.to_owned()));
    };
    let client = AcmeClient::new(programs::directory(), Arc::new(pebble.way()), Arc::new(SystemClock));
    let place = Place {
        names: ("data.ornis.example.org", "ai.ornis.example.org"),
        publish: &publish,
        pause: Duration::from_millis(200),
    };
    let chain = authority_suite::suite(&client, &place);
    let window = client.window(&chain).expect("an answer").expect("Pebble has windows");
    assert!(window.start < window.end);

    let mut domain = domain.lock().expect("no panic");
    for (name, value) in published.lock().expect("no panic").iter() {
        domain.remove(name, value).expect("deleted");
        assert_eq!(domain.has(name, value), Ok(false));
    }
    assert_eq!(domain.sweep(), Ok(false), "nothing is left");
}

//! The suite of every authority (ARC-2.2), against the one of the tests and against the real client before a server that
//! speaks ACME. `crates/ornis-issuing-helper/tests/real_programs.rs` runs it against Pebble.
#![allow(clippy::expect_used, reason = "ENG-1.2 forbids `expect` outside tests")]

mod support;
#[path = "support/suite.rs"]
mod the_suite;

use ornis_acme::{AcmeClient, SimulatedAuthority};
use std::sync::Arc;
use std::time::Duration;
use support::{Records, Server, Way, clock, directory};
use the_suite::{Place, suite};

fn publish(records: &Records) -> impl Fn(&str, &str) {
    let records = records.clone();
    move |name, value| records.add(name, value)
}

fn place(publish: &dyn Fn(&str, &str)) -> Place<'_> {
    Place {
        names: ("data.company.example", "ai.company.example"),
        publish,
        pause: Duration::ZERO,
    }
}

#[test]
fn arc_2_2_the_authority_of_the_tests_passes_the_suite() {
    let records = Records::default();
    let read = records.clone();
    let authority = SimulatedAuthority::new(clock(), move |name| read.of(name)).expect("an authority");
    suite(&authority, &place(&publish(&records)));
}

#[test]
fn arc_2_2_the_client_passes_the_suite_before_a_server_that_speaks_acme() {
    let records = Records::default();
    let server = Arc::new(Server::new(records.clone()));
    let client = AcmeClient::new(directory(), Arc::new(Way(server)), clock());
    suite(&client, &place(&publish(&records)));
}

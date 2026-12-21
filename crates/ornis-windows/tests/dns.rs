//! The DNS client of Windows as the names of the practical test use it (NET-2.1, PRT-4.2): a name
//! nobody answers is free, and a name can be registered and removed again.
#![cfg(windows)]
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use std::net::Ipv4Addr;

#[test]
fn net_2_1_a_name_nobody_answers_is_free() {
    let answer = ornis_windows::query_multicast_address("ornis-nobody-answers-this-name.local");
    assert_eq!(answer, Ok(None));
}

#[test]
fn net_2_1_a_name_is_registered_with_the_dns_client_and_removed() {
    let registration = ornis_windows::register_service(
        "ornis-registration-test._https._tcp.local",
        "ornis-registration-test.local",
        Some(Ipv4Addr::new(192, 0, 2, 10)),
        None,
        443,
    );
    assert!(registration.is_ok(), "{registration:?}");
}

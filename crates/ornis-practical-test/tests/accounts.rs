//! The first administrator, its one-time link and the client of the test, through the calls of the
//! administration interface (PRT-3.2 to PRT-3.6).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_practical_test::administration::{Administration, CallError, Values, call_request};
use ornis_practical_test::candidate::CandidateName;
use ornis_practical_test::catalog::{Key, Message};
use ornis_practical_test::pins::Pins;
use ornis_practical_test::provider::{Accounts, prepare_accounts, wait_ready};
use std::time::Duration;
use support::{FakeCandidate, Recorder, administration_key};

fn pins() -> Pins {
    Pins::pinned().expect("the pinned file")
}

fn prepare_with(candidate: &FakeCandidate, output: &mut Recorder) -> Result<Accounts, CallError> {
    let pins = pins();
    let pin = pins.of(CandidateName::PocketId).expect("Pocket ID");
    let key = administration_key();
    let administration = Administration {
        pin,
        api: candidate,
        key: &key,
    };
    prepare_accounts(&administration, "office", output)
}

fn prepare(candidate: &FakeCandidate) -> (Accounts, Recorder) {
    let mut output = Recorder::default();
    let accounts = prepare_with(candidate, &mut output).expect("the accounts");
    (accounts, output)
}

#[test]
fn prt_3_3_the_first_run_creates_admin_prints_its_link_once_and_creates_the_client() {
    let candidate = FakeCandidate::default();
    let (accounts, output) = prepare(&candidate);
    assert_eq!(accounts, Accounts::First);
    let link = format!("https://office-id.local:8443/lc/{}", support::ONE_TIME_TOKEN);
    assert_eq!(
        output.messages,
        vec![Message::new(Key::FirstAdministrator).with("link", link)]
    );
    assert_eq!(
        candidate.calls(),
        vec![
            "GET /api/admin/users?search=admin",
            "POST /api/admin/users",
            "POST /api/admin/users/user-1/one-time-access-token",
            "POST /api/admin/clients",
        ]
    );
    let created = candidate.body_of("POST /api/admin/users");
    assert_eq!(created["username"], "admin");
    assert_eq!(created["isAdmin"], true);
    assert!(created.get("email").is_none());
}

#[test]
fn prt_3_4_the_client_is_public_with_pkce_its_redirect_and_access_tokens_of_300_seconds() {
    let candidate = FakeCandidate::default();
    let _prepared = prepare(&candidate);
    let client = candidate.body_of("POST /api/admin/clients");
    assert_eq!(client["id"], "ornis-practical-test");
    assert_eq!(client["isPublic"], true);
    assert_eq!(client["pkceEnabled"], true);
    assert_eq!(
        client["callbackURLs"],
        serde_json::json!(["https://office.local/callback"])
    );
    assert_eq!(client["accessTokenDurationMinutes"], 5);
}

#[test]
fn prt_3_3_every_other_run_creates_no_user_prints_a_new_link_and_updates_the_client() {
    let candidate = FakeCandidate::with_administrator(true);
    let (accounts, output) = prepare(&candidate);
    assert_eq!(accounts, Accounts::Kept);
    let link = format!("https://office-id.local:8443/lc/{}", support::ONE_TIME_TOKEN);
    assert_eq!(
        output.messages,
        vec![Message::new(Key::FirstAdministrator).with("link", link)]
    );
    assert_eq!(
        candidate.calls(),
        vec![
            "GET /api/admin/users?search=admin",
            "POST /api/admin/users/user-1/one-time-access-token",
            "PUT /api/admin/clients/ornis-practical-test",
        ]
    );
}

#[test]
fn prt_3_6_the_client_gets_the_redirect_address_of_the_run() {
    let candidate = FakeCandidate::with_administrator(true);
    let _prepared = prepare(&candidate);
    let client = candidate.body_of("PUT /api/admin/clients/ornis-practical-test");
    assert_eq!(
        client["callbackURLs"],
        serde_json::json!(["https://office.local/callback"])
    );
}

#[test]
fn prt_3_4_a_client_that_is_missing_is_created_again() {
    let candidate = FakeCandidate::with_administrator(false);
    let (accounts, output) = prepare(&candidate);
    assert_eq!(accounts, Accounts::Kept);
    assert_eq!(output.messages.len(), 1);
    assert_eq!(
        candidate.calls()[2..],
        ["PUT /api/admin/clients/ornis-practical-test", "POST /api/admin/clients"]
    );
}

#[test]
fn prt_3_4_an_update_refused_for_another_reason_creates_no_client() {
    let candidate = FakeCandidate::with_administrator(true);
    candidate.update_status.store(500, std::sync::atomic::Ordering::SeqCst);
    let mut output = Recorder::default();
    assert_eq!(
        prepare_with(&candidate, &mut output),
        Err(CallError::Refused("update_client".to_owned()))
    );
    assert_eq!(candidate.calls().len(), 3);
}

#[test]
fn prt_3_2_every_call_carries_the_static_administration_key_in_the_pinned_header() {
    let pins = pins();
    let pin = pins.of(CandidateName::PocketId).expect("Pocket ID");
    let call = pin.call("deactivate_user").expect("a call");
    let values = Values::from([("user_id".to_owned(), "user-2".to_owned())]);
    let request = call_request(call, "X-API-Key", &administration_key(), &values);
    assert_eq!(request.method, "PATCH");
    assert_eq!(request.target, "/api/admin/users/user-2");
    assert!(
        request
            .headers
            .contains(&("X-API-Key".to_owned(), administration_key().expose().to_owned()))
    );
    assert!(
        request
            .headers
            .contains(&("content-type".to_owned(), "application/merge-patch+json".to_owned()))
    );
    assert_eq!(request.body, br#"{"disabled":true}"#);
}

#[test]
fn prt_2_3_the_candidate_is_ready_when_its_discovery_document_answers_200() {
    let ready = FakeCandidate::default();
    assert!(wait_ready(&ready, Duration::ZERO, Duration::from_millis(50)));
    let late = FakeCandidate::ready_after(3);
    assert!(wait_ready(&late, Duration::from_millis(1), Duration::from_secs(5)));
    assert_eq!(late.calls().len(), 4);
    let never = FakeCandidate::ready_after(usize::MAX);
    assert!(!wait_ready(
        &never,
        Duration::from_millis(10),
        Duration::from_millis(35)
    ));
    assert!(never.calls().len() <= 4);
}

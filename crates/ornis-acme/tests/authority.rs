//! The suite of every authority (ARC-2.2), against the one of the tests and against the real client before a server that
//! speaks ACME. `tests/acme/` runs it against Pebble.
#![allow(clippy::expect_used, clippy::panic, reason = "ENG-1.2 forbids them outside tests")]

mod support;

use ornis_acme::{AcmeAuthority, AcmeClient, AcmeError, OrderStep, SimulatedAuthority, mark_of};
use std::sync::Arc;
use support::{Records, Server, Way, clock, directory, request};

const NAME: &str = "data.company.example";

/// What every authority does with an order, from its account to its certificate.
fn suite(authority: &dyn AcmeAuthority, records: &Records) {
    assert!(authority.terms().expect("the terms").is_some());
    let account = authority.register(None).expect("an account");
    assert!(account.key.contains("PRIVATE KEY"));
    assert!(!format!("{account:?}").contains("PRIVATE KEY"));

    let order = authority.order(&account, NAME, None).expect("an order");
    let step = authority.look(&account, &order).expect("the order");
    let OrderStep::Challenge { value } = step.clone() else {
        panic!("it waits for the record, not for {step:?}");
    };
    assert_eq!(value.len(), 43);
    assert_eq!(
        authority.look(&account, &order),
        Ok(step),
        "a cut does not change the value"
    );

    records.add(NAME, &value);
    authority.answer(&account, &order).expect("it looks at the record");
    let steps = std::iter::from_fn(|| authority.look(&account, &order).ok()).take(20);
    let after = { steps }.find(|step| *step != OrderStep::Checking);
    assert_eq!(after, Some(OrderStep::Ready));

    authority
        .finalize(&account, &order, &request(NAME))
        .expect("it takes the request");
    let steps = std::iter::from_fn(|| authority.look(&account, &order).ok()).take(20);
    let after = { steps }.find(|step| *step != OrderStep::Issuing);
    assert_eq!(after, Some(OrderStep::Issued));
    let chain = authority.certificate(&account, &order).expect("the certificate");
    assert!(chain.matches("BEGIN CERTIFICATE").count() >= 1);
    assert!(mark_of(&chain).is_some());

    let next = authority
        .order(&account, NAME, Some(&chain))
        .expect("an order that replaces it");
    assert_ne!(next, order);
    failed_orders(authority, &account);
}

/// A name that is not proved, and an order that the authority does not know.
fn failed_orders(authority: &dyn AcmeAuthority, account: &ornis_acme::Account) {
    let order = authority.order(account, "ai.company.example", None).expect("an order");
    authority.answer(account, &order).expect("it looks at the record");
    let steps = std::iter::from_fn(|| authority.look(account, &order).ok()).take(20);
    let after = { steps }.find(|step| *step != OrderStep::Checking);
    assert_eq!(after, Some(OrderStep::Failed));

    let unknown = format!("{}999", order.trim_end_matches(char::is_numeric));
    assert_eq!(authority.look(account, &unknown), Err(AcmeError::Gone));
}

#[test]
fn arc_2_2_the_authority_of_the_tests_passes_the_suite() {
    let records = Records::default();
    let read = records.clone();
    let authority = SimulatedAuthority::new(clock(), move |name| read.of(name)).expect("an authority");
    suite(&authority, &records);
}

#[test]
fn arc_2_2_the_client_passes_the_suite_before_a_server_that_speaks_acme() {
    let records = Records::default();
    let server = Arc::new(Server::new(records.clone()));
    suite(&AcmeClient::new(directory(), Arc::new(Way(server)), clock()), &records);
}

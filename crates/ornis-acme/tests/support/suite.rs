//! The suite of every authority (ARC-2.2): that of the tests, the real client before a server of the tests, and the real
//! client before Pebble (`tests/acme/`).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test support; ENG-1.2 forbids them outside tests"
)]

use ornis_acme::{Account, AcmeAuthority, AcmeError, OrderStep, mark_of};
use std::time::Duration;

/// What the suite needs of the place where it runs.
pub struct Place<'place> {
    /// A name whose record is published, and one whose record is not.
    pub names: (&'place str, &'place str),
    /// Publishes the value of the challenge of a name.
    pub publish: &'place dyn Fn(&str, &str),
    /// How long the authority may take between two looks.
    pub pause: Duration,
}

/// The first step of `order` that is not `waits`.
fn after(
    authority: &dyn AcmeAuthority,
    account: &Account,
    order: &str,
    waits: &OrderStep,
    pause: Duration,
) -> OrderStep {
    for _ in 0..100 {
        let step = authority.look(account, order).expect("the order");
        if step != *waits {
            return step;
        }
        std::thread::sleep(pause);
    }
    panic!("it waits for ever at {waits:?}");
}

/// A request for a certificate for `name` with a new key.
fn request(name: &str) -> String {
    let key = rcgen::KeyPair::generate().expect("a key");
    let params = rcgen::CertificateParams::new(vec![name.to_owned()]).expect("a name");
    params.serialize_request(&key).expect("a request").pem().expect("PEM")
}

/// What every authority does with an order, from its account to its certificate, which is given back.
pub fn suite(authority: &dyn AcmeAuthority, place: &Place<'_>) -> String {
    let (name, unproved) = place.names;
    assert!(authority.terms().expect("the terms").is_some());
    let account = authority.register(None).expect("an account");
    assert!(account.key.contains("PRIVATE KEY"));
    assert!(!format!("{account:?}").contains("PRIVATE KEY"));

    let order = authority.order(&account, name, None).expect("an order");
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

    (place.publish)(name, &value);
    authority.answer(&account, &order).expect("it looks at the record");
    let step = after(authority, &account, &order, &OrderStep::Checking, place.pause);
    assert_eq!(step, OrderStep::Ready);

    authority
        .finalize(&account, &order, &request(name))
        .expect("it takes the request");
    let step = after(authority, &account, &order, &OrderStep::Issuing, place.pause);
    assert_eq!(step, OrderStep::Issued);
    let chain = authority.certificate(&account, &order).expect("the certificate");
    assert!(chain.matches("BEGIN CERTIFICATE").count() >= 1);
    assert!(mark_of(&chain).is_some());

    let same = authority.register(Some(&account));
    assert_eq!(same, Ok(account.clone()), "the same key is the same account");
    let next = authority
        .order(&account, name, Some(&chain))
        .expect("an order that replaces it");
    assert_ne!(next, order);

    // A name that is not proved, and an order that the authority does not know.
    let order = authority.order(&account, unproved, None).expect("an order");
    authority.answer(&account, &order).expect("it looks at the record");
    let step = after(authority, &account, &order, &OrderStep::Checking, place.pause);
    assert_eq!(step, OrderStep::Failed);
    let unknown = format!("{}999", order.trim_end_matches(char::is_numeric));
    assert_eq!(authority.look(&account, &unknown), Err(AcmeError::Gone));
    chain
}

//! The randomness interface (ENG-1.7) and the identifier of a task (ARC-4.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_random::{CountingRandomness, FailingRandomness, Randomness, RandomnessError};
use ornis_random::{SystemRandomness, TaskIdentifier};

/// What every source of randomness that works keeps.
fn conformance(source: &dyn Randomness) {
    let mut first = [0; 32];
    let mut second = [0; 32];
    source.fill(&mut first).expect("the source works");
    source.fill(&mut second).expect("the source works");
    assert_ne!(first, second);
    assert_ne!(first, [0; 32]);
    source.fill(&mut []).expect("no byte is a valid request");
}

#[test]
fn arc_2_2_every_source_of_randomness_passes_the_same_suite() {
    conformance(&SystemRandomness);
    conformance(&CountingRandomness::starting_at(1));
}

#[test]
fn eng_1_7_the_same_randomness_gives_the_same_bytes() {
    let draw = || TaskIdentifier::draw(&CountingRandomness::starting_at(0)).expect("bytes");
    assert_eq!(draw(), draw());
    assert_eq!(draw().to_string(), "000102030405060708090a0b0c0d0e0f");
}

#[test]
fn arc_4_1_an_identifier_is_read_back_and_any_other_form_is_refused() {
    let identifier = TaskIdentifier::draw(&SystemRandomness).expect("bytes");
    assert_eq!(TaskIdentifier::parse(&identifier.to_string()), Some(identifier));
    for text in [
        "",
        "0",
        "000102030405060708090A0B0C0D0E0F",
        "+0102030405060708090a0b0c0d0e0f0",
    ] {
        assert_eq!(TaskIdentifier::parse(text), None, "{text}");
    }
}

#[test]
fn arc_4_4_a_source_that_fails_gives_no_identifier() {
    assert_eq!(TaskIdentifier::draw(&FailingRandomness), Err(RandomnessError));
}

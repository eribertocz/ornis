//! The door of the bundled provider, in memory (IDP-4), and what its adapter does with hostile answers.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "../../../tests/identity/conformance.rs"]
mod conformance;

use ornis_clock::{Clock, ManualClock};
use ornis_identity::{Secret, SimulatedProvider};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

#[test]
fn arc_2_2_idp_4_4_the_provider_in_memory_passes_the_suite() {
    let clock = ManualClock::at(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000));
    let provider = SimulatedProvider::new(Arc::new(clock.clone()));
    let plan = conformance::plan(Secret::new("an-invented-secret-of-ornis"));
    conformance::a_preparation_can_run_again(&provider, &plan);
    conformance::a_client_has_two_secrets_until_one_of_them_goes(&provider, &plan);
    let enters = |code: &Secret| provider.use_code(code);
    let somebody = conformance::Person {
        enters: &enters,
        rests: &|| {},
    };
    conformance::passes(&provider, &plan, &somebody, clock.now());
}

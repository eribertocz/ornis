//! A failed renewal (NET-2.7).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_authority::{RENEWAL_FAILED, RenewalFailure, Validity};
use std::time::{Duration, SystemTime};
use support::DAY;

const HOUR: Duration = Duration::from_secs(60 * 60);

fn validity() -> Validity {
    Validity::starting_before(SystemTime::UNIX_EPOCH + Duration::from_secs(support::NOW), 30 * DAY)
}

#[test]
fn net_2_7_a_failed_renewal_is_retried_every_hour() {
    let failed_at = validity().not_before + 20 * DAY;
    let failure = RenewalFailure::at(failed_at, validity());
    assert_eq!(failure.next_attempt, failed_at + HOUR);
    assert_eq!(failure.code(), "ORN_NET_RENEWAL_FAILED");
}

#[test]
fn net_2_7_a_failed_renewal_is_severe_when_less_than_7_days_remain() {
    let not_after = validity().not_after;
    assert!(!RenewalFailure::at(not_after - 7 * DAY, validity()).severe);
    assert!(RenewalFailure::at(not_after - 7 * DAY + Duration::from_secs(1), validity()).severe);
    assert!(RenewalFailure::at(not_after + HOUR, validity()).severe);
}

#[test]
fn net_2_7_the_code_of_a_failed_renewal_is_in_the_registry() {
    let registry = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/reference/codes.md"))
        .expect("the registry of codes");
    assert!(registry.contains(&format!("| `{RENEWAL_FAILED}` | NET-2.7, NET-3.4 |")));
}

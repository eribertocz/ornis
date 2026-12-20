//! A failed renewal of a leaf (NET-2.7): retried every hour, severe when less than 7 days remain.

use crate::Validity;
use std::time::{Duration, SystemTime};

/// The code of a certificate that could not be renewed (NET-2.7).
pub const RENEWAL_FAILED: &str = "ORN_NET_RENEWAL_FAILED";
/// The wait before a failed renewal is tried again (NET-2.7).
pub const RENEWAL_RETRY: Duration = Duration::from_secs(60 * 60);
/// Below this time left, a failed renewal gives a severe notice (NET-2.7).
pub const SEVERE_REMAINING: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// What follows a renewal that failed at a given moment (`ORN_NET_RENEWAL_FAILED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenewalFailure {
    /// When the renewal is tried again.
    pub next_attempt: SystemTime,
    /// Whether the notice is severe: less than 7 days remain.
    pub severe: bool,
}

impl RenewalFailure {
    /// The failure, at `failed_at`, of the renewal of a certificate valid during `validity`.
    pub fn at(failed_at: SystemTime, validity: Validity) -> Self {
        let remaining = validity.not_after.duration_since(failed_at).unwrap_or(Duration::ZERO);
        Self {
            next_attempt: failed_at + RENEWAL_RETRY,
            severe: remaining < SEVERE_REMAINING,
        }
    }

    /// The code of the registry.
    pub const fn code(&self) -> &'static str {
        RENEWAL_FAILED
    }
}

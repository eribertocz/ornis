//! The validity of certificates, from the clock (ENG-1.7, NET-2.7).

use rcgen::CertificateParams;
use std::time::{Duration, SystemTime};

/// How far in the past a certificate starts, so that a device whose clock is a little behind
/// accepts it (NET-2.7).
pub const START_IN_THE_PAST: Duration = Duration::from_secs(5 * 60);

/// The period a certificate is valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Validity {
    /// The first moment of validity.
    pub not_before: SystemTime,
    /// The last moment of validity.
    pub not_after: SystemTime,
}

impl Validity {
    /// A validity of `life` that starts [`START_IN_THE_PAST`] before `now`.
    pub fn starting_before(now: SystemTime, life: Duration) -> Self {
        let not_before = now.checked_sub(START_IN_THE_PAST).unwrap_or(SystemTime::UNIX_EPOCH);
        Self {
            not_before,
            not_after: not_before + life,
        }
    }

    /// The length of the validity.
    pub fn life(&self) -> Duration {
        self.not_after.duration_since(self.not_before).unwrap_or(Duration::ZERO)
    }

    /// Set the validity of `params`.
    pub(crate) fn apply(&self, params: &mut CertificateParams) {
        params.not_before = self.not_before.into();
        params.not_after = self.not_after.into();
    }
}

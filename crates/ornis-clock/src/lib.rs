//! The clock interface of `ornis` (ENG-1.7): the only place that reads the time.
//!
//! Every other crate receives a [`Clock`] and never reads the time itself, so that the same
//! input and the same clock give the same output, and tests set the time they need.
#![forbid(unsafe_code)]

pub mod instant;
mod monotonic;
mod zone;

pub use monotonic::{Lifetime, ManualClock, Monotonic, SystemMonotonic};
pub use zone::{Date, FixedZone, HourOfDay, SystemZone, Zone, ZoneSource};

use std::time::{Duration, SystemTime};

/// A source of the current time.
pub trait Clock {
    /// The current time.
    fn now(&self) -> SystemTime;
}

/// The clock of the system: the time the operating system gives.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// A clock that always gives the time it was set to, for tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedClock {
    now: SystemTime,
}

impl FixedClock {
    /// A clock stopped at `now`.
    pub const fn at(now: SystemTime) -> Self {
        Self { now }
    }

    /// A clock stopped at `seconds` after the Unix epoch.
    pub fn at_unix_seconds(seconds: u64) -> Self {
        Self::at(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
    }

    /// A clock stopped `elapsed` later than this one.
    pub fn later(self, elapsed: Duration) -> Self {
        Self::at(self.now + elapsed)
    }
}

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        self.now
    }
}

/// A moment on the monotonic clock of the system, for waits that a change of the system time
/// must not shorten or lengthen (PRC-4.4).
#[derive(Clone, Copy, Debug)]
pub struct Deadline {
    at: std::time::Instant,
}

impl Deadline {
    /// The moment `wait` from now.
    pub fn after(wait: Duration) -> Self {
        Self {
            at: std::time::Instant::now() + wait,
        }
    }

    /// The time left until the moment, or `None` once it has passed.
    pub fn remaining(&self) -> Option<Duration> {
        self.at
            .checked_duration_since(std::time::Instant::now())
            .filter(|left| !left.is_zero())
    }
}

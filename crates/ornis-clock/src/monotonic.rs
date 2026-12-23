//! The monotonic clock (PRC-4.4): the time that passes, whatever happens to the system clock.

use crate::Clock;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// A source of elapsed time that no change of the system clock moves.
pub trait Monotonic {
    /// The time since a fixed moment, the same for every reading of this source.
    fn elapsed(&self) -> Duration;
}

/// The monotonic clock of the system, which counts the time the computer slept too:
/// `CLOCK_BOOTTIME` on Linux, `CLOCK_MONOTONIC` on macOS and that of the standard library on
/// Windows. Its fixed moment never changes: on Linux and macOS no reading can fail.
#[derive(Clone, Copy, Debug)]
pub struct SystemMonotonic {
    #[cfg(not(unix))]
    origin: std::time::Instant,
}

impl SystemMonotonic {
    /// The monotonic clock of this system.
    pub fn new() -> Self {
        Self {
            #[cfg(not(unix))]
            origin: std::time::Instant::now(),
        }
    }
}

impl Default for SystemMonotonic {
    fn default() -> Self {
        Self::new()
    }
}

/// The clock of the system that counts the sleep of the computer.
#[cfg(target_os = "linux")]
const COUNTS_THE_SLEEP: rustix::time::ClockId = rustix::time::ClockId::Boottime;
/// The clock of the system that counts the sleep of the computer.
#[cfg(all(unix, not(target_os = "linux")))]
const COUNTS_THE_SLEEP: rustix::time::ClockId = rustix::time::ClockId::Monotonic;

impl Monotonic for SystemMonotonic {
    #[cfg(unix)]
    fn elapsed(&self) -> Duration {
        let time = rustix::time::clock_gettime(COUNTS_THE_SLEEP);
        // Neither part is ever negative on a clock that starts with the computer.
        let seconds = u64::try_from(time.tv_sec).unwrap_or(0);
        Duration::from_secs(seconds) + Duration::from_nanos(u64::try_from(time.tv_nsec).unwrap_or(0))
    }

    #[cfg(not(unix))]
    fn elapsed(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// The use of something for a limited time, measured with the monotonic clock (PRC-4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lifetime {
    ends: Duration,
}

impl Lifetime {
    /// A lifetime of `length` that starts now on `clock`.
    pub fn starting_now(clock: &dyn Monotonic, length: Duration) -> Self {
        Self {
            ends: clock.elapsed().saturating_add(length),
        }
    }

    /// The time left on `clock`, the same clock it started with; `None` once it has ended.
    pub fn remaining(&self, clock: &dyn Monotonic) -> Option<Duration> {
        self.ends.checked_sub(clock.elapsed()).filter(|left| !left.is_zero())
    }
}

/// A clock moved by hand, for tests: both its system time and its monotonic time. Its copies
/// share the same time.
#[derive(Clone, Debug)]
pub struct ManualClock {
    times: Arc<Mutex<(SystemTime, Duration)>>,
}

impl ManualClock {
    /// A clock whose system time is `now`.
    pub fn at(now: SystemTime) -> Self {
        Self {
            times: Arc::new(Mutex::new((now, Duration::ZERO))),
        }
    }

    /// Let `time` pass on both clocks.
    pub fn advance(&self, time: Duration) {
        let mut times = self.times.lock().unwrap_or_else(PoisonError::into_inner);
        times.0 += time;
        times.1 += time;
    }

    /// Move the system clock to `now`, as a person or a time server does; no time passes.
    pub fn move_system_clock(&self, now: SystemTime) {
        self.times.lock().unwrap_or_else(PoisonError::into_inner).0 = now;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> SystemTime {
        self.times.lock().unwrap_or_else(PoisonError::into_inner).0
    }
}

impl Monotonic for ManualClock {
    fn elapsed(&self) -> Duration {
        self.times.lock().unwrap_or_else(PoisonError::into_inner).1
    }
}

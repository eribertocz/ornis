//! The monotonic clock (PRC-4.4): the time that passes, whatever happens to the system clock.

use crate::Clock;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// A source of elapsed time that no change of the system clock moves.
pub trait Monotonic {
    /// The time since a fixed moment, the same for every reading of this source.
    fn elapsed(&self) -> Duration;
}

/// The monotonic clock of the system. On Linux it is the time since the computer started, which
/// also counts the time the computer slept; elsewhere it is that of the standard library.
#[derive(Clone, Copy, Debug)]
pub struct SystemMonotonic {
    origin: Instant,
    counts_from_boot: bool,
}

impl SystemMonotonic {
    /// The monotonic clock of this system.
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            counts_from_boot: since_boot().is_some(),
        }
    }
}

impl Default for SystemMonotonic {
    fn default() -> Self {
        Self::new()
    }
}

impl Monotonic for SystemMonotonic {
    fn elapsed(&self) -> Duration {
        let boot = if self.counts_from_boot { since_boot() } else { None };
        boot.unwrap_or_else(|| self.origin.elapsed())
    }
}

/// The time since the computer started, its sleep included, where the system gives it.
fn since_boot() -> Option<Duration> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    uptime(&std::fs::read_to_string("/proc/uptime").ok()?)
}

/// The first number of `/proc/uptime`: seconds with two decimals.
fn uptime(text: &str) -> Option<Duration> {
    let (seconds, hundredths) = text.split_whitespace().next()?.split_once('.')?;
    let hundredths = (hundredths.len() == 2).then(|| hundredths.parse::<u64>().ok())??;
    let seconds = seconds.parse::<u64>().ok()?;
    Some(Duration::from_secs(seconds) + Duration::from_millis(hundredths * 10))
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

#[cfg(test)]
mod tests {
    use super::uptime;
    use std::time::Duration;

    #[test]
    fn prc_4_4_the_time_since_boot_is_read_and_anything_else_refused() {
        assert_eq!(uptime("350.07 1200.50\n"), Some(Duration::from_millis(350_070)));
        for text in ["", "350", "350.1 2", "x.07 1", "-3.00 1"] {
            assert_eq!(uptime(text), None, "{text}");
        }
    }
}

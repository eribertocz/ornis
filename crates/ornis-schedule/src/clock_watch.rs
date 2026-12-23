//! Whether the clock of the computer moved away from the time of the last trusted answer, such
//! as a certificate or the compatibility table (PRC-4.4).

use ornis_clock::{Clock, Monotonic};
use std::time::{Duration, SystemTime};

/// The greatest difference that is not a move: 5 minutes.
pub const GREATEST_MOVE: Duration = Duration::from_secs(5 * 60);

/// What a check of the clock says about its notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockCheck {
    /// The clock is wrong: the severe notice `notice.clock-moved` is due.
    Moved,
    /// A trusted answer agrees with the clock: the notice is solved.
    Right,
    /// Nothing is known to be wrong, and an open notice stays.
    NothingNew,
}

/// The last trusted answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockWatch {
    trusted: Option<SystemTime>,
    /// When the answer came, on the monotonic clock of this run of the program.
    received: Option<Duration>,
}

fn apart(one: SystemTime, other: SystemTime) -> bool {
    let difference = one.duration_since(other).unwrap_or_else(|error| error.duration());
    difference > GREATEST_MOVE
}

impl ClockWatch {
    /// The watch after a start, when only the time of the last answer is remembered.
    pub const fn after_start(trusted: Option<SystemTime>) -> Self {
        Self {
            trusted,
            received: None,
        }
    }

    /// Take a trusted answer that says that it is `trusted` now.
    pub fn answer(&mut self, trusted: SystemTime, clock: &dyn Clock, monotonic: &dyn Monotonic) -> ClockCheck {
        self.trusted = Some(trusted);
        self.received = Some(monotonic.elapsed());
        if apart(clock.now(), trusted) {
            ClockCheck::Moved
        } else {
            ClockCheck::Right
        }
    }

    /// Compare the clock with the last answer: with the time that passed since it, or after a
    /// start, only whether the clock is before it.
    pub fn check(&self, clock: &dyn Clock, monotonic: &dyn Monotonic) -> ClockCheck {
        let Some(trusted) = self.trusted else {
            return ClockCheck::NothingNew;
        };
        let now = clock.now();
        let moved = match self.received {
            Some(received) => apart(now, trusted + monotonic.elapsed().saturating_sub(received)),
            None => now < trusted && apart(now, trusted),
        };
        if moved {
            ClockCheck::Moved
        } else {
            ClockCheck::NothingNew
        }
    }
}

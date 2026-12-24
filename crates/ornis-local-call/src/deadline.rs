//! The time that is left for one connection.

use crate::door::CallError;
use ornis_clock::{Monotonic, SystemMonotonic};
use std::time::Duration;

/// The end of a time that began now: a byte that arrives now and then does not make it longer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Deadline {
    clock: SystemMonotonic,
    end: Duration,
}

impl Deadline {
    /// The end of `time` from now.
    pub fn after(time: Duration) -> Self {
        let clock = SystemMonotonic::new();
        Self {
            clock,
            end: clock.elapsed() + time,
        }
    }

    /// What is left of it, never zero.
    pub fn left(&self) -> Result<Duration, CallError> {
        let left = self.end.saturating_sub(self.clock.elapsed());
        if left.is_zero() { Err(CallError::Late) } else { Ok(left) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_1_3_the_time_of_a_connection_ends_whatever_arrives() {
        let deadline = Deadline::after(Duration::from_millis(30));
        assert!(deadline.left().is_ok_and(|left| left <= Duration::from_millis(30)));
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(deadline.left(), Err(CallError::Late));
    }
}

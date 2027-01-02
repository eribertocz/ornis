//! A door where the orders of a test meet: between the lock that an order takes and the task that it begins, it draws the name of
//! that task.
#![allow(dead_code, reason = "test support, not used whole by every test program")]

use ornis_random::{Randomness, RandomnessError, SystemRandomness};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

/// How long the first one waits at most: a test that is right never gets there.
const LONG: Duration = Duration::from_secs(30);
/// The bytes of the name of a task.
const TASK: usize = 16;

#[derive(Default)]
struct Seen {
    /// How many orders have to come before one goes on; none when nobody meets.
    awaited: usize,
    /// Those that are between their lock and their task, and those that were answered without it.
    came: usize,
}

/// The randomness of the program behind the console, whose copies are the same. It is that of the system.
#[derive(Clone, Default)]
pub struct Meeting(Arc<(Mutex<Seen>, Condvar)>);

impl Meeting {
    /// From now on an order waits, when it has the lock and no task yet, until `orders` came there or were answered.
    pub fn of(&self, orders: usize) {
        let seen = Seen {
            awaited: orders,
            came: 0,
        };
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = seen;
    }

    /// One came, or was answered.
    pub fn one_came(&self) {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner).came += 1;
        self.0.1.notify_all();
    }
}

impl Randomness for Meeting {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomnessError> {
        SystemRandomness.fill(bytes)?;
        let (seen, changed) = &*self.0;
        if bytes.len() == TASK && seen.lock().unwrap_or_else(PoisonError::into_inner).awaited > 0 {
            self.one_came();
            let waits = seen.lock().unwrap_or_else(PoisonError::into_inner);
            let all = changed.wait_timeout_while(waits, LONG, |seen| seen.came < seen.awaited);
            let is_late = all.unwrap_or_else(PoisonError::into_inner).1.timed_out();
            assert!(!is_late, "the other order neither came nor was answered");
        }
        Ok(())
    }
}

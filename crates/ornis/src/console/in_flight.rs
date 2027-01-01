//! The orders that are being done: a task that nothing may follow begins once they ended, and no other one begins (ADM-7.1).

use super::behind::Shown;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// How the operations that change nothing begin, by the document.
const READS: [&str; 2] = ["get", "count"];

#[derive(Default)]
struct Counted {
    orders: usize,
    is_closed: bool,
}

/// How many go on now, and whether another one may begin.
#[derive(Default)]
pub struct InFlight(Mutex<Counted>);

/// One that goes on, until this is dropped.
pub struct OneOrder<'console>(&'console InFlight);

impl InFlight {
    fn counted(&self) -> MutexGuard<'_, Counted> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Begin one; `None` when a task that nothing may follow is about to begin.
    fn begin(&self) -> Option<OneOrder<'_>> {
        let mut counted = self.counted();
        (!counted.is_closed).then(|| {
            counted.orders += 1;
            OneOrder(self)
        })
    }
}

impl Drop for OneOrder<'_> {
    fn drop(&mut self) {
        self.0.counted().orders -= 1;
    }
}

/// Whether `operation` changes something.
pub(super) fn is_order(operation: &str) -> bool {
    !READS.iter().any(|read| operation.starts_with(read))
}

impl Shown {
    /// Begin one, which goes on for as long as the result is kept; `None` when a task that nothing may follow is about to begin.
    pub fn begin_order(&self) -> Option<OneOrder<'_>> {
        self.in_flight.begin()
    }

    /// Whether orders may begin from now on. Those that go on end.
    pub fn take_orders(&self, may_begin: bool) {
        self.in_flight.counted().is_closed = !may_begin;
    }

    /// Whether one goes on.
    pub fn has_orders(&self) -> bool {
        self.in_flight.counted().orders > 0
    }
}

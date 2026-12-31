//! The lines that the console leaves in the log (ARC-4.1): one for each order and for each refusal of somebody who works, and one a
//! minute for everybody else, so that nobody of the network pushes the others out of it (PRC-8.1).

use crate::console::Console;
use crate::program::Program;
use ornis_random::TaskIdentifier;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// How often those that nobody knows have a line.
const EACH: Duration = Duration::from_secs(60);

/// What was refused to whoever has no session and no role, and has no line yet.
#[derive(Default)]
pub(crate) struct Unheard(Mutex<(Option<Duration>, u64)>);

impl Unheard {
    /// One more at `now`: how many since the last line, when it is time for another.
    fn count(&self, now: Duration) -> Option<u64> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (last, waiting) = &mut *kept;
        if last.is_some_and(|last| now.saturating_sub(last) < EACH) {
            *waiting = waiting.saturating_add(1);
            return None;
        }
        *last = Some(now);
        Some(std::mem::take(waiting))
    }
}

impl<P: Program> Console<P> {
    /// Leave a line of how the request `identifier`, of an operation, ended. One that `is_heard` has its own: it is of somebody who
    /// worked with the console when it came, also when it ended its session.
    pub(crate) fn tell(&self, identifier: TaskIdentifier, (operation, outcome): (&str, &str), is_heard: bool) {
        let Ok(program) = self.program() else { return };
        if is_heard {
            return program.log(identifier, operation, outcome);
        }
        match self.unheard.count(self.sessions.now()) {
            Some(0) => program.log(identifier, operation, outcome),
            Some(others) => program.log(
                identifier,
                operation,
                &format!("{outcome}, and {others} more before it"),
            ),
            None => {}
        }
    }
}

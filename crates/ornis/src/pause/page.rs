//! The door of the page of a pause (NET-4.4), and its test implementation.

use crate::office::OfficeError;
use ornis_random::TaskIdentifier;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// What the page says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// An administrator paused Ornis: nobody knows until when.
    Paused,
    /// A task goes on, which should end at this instant (ADM-3.1).
    Maintenance {
        /// It.
        until: SystemTime,
    },
}

/// Why the page is not shown. It never stops a task: the services stop all the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotShown {
    /// This installation has no page: it has no Ceyx, or no address yet.
    NoPage,
    /// Ceyx has its port.
    Busy,
    /// The system did not do it.
    Office(OfficeError),
}

impl<E: Into<OfficeError>> From<E> for NotShown {
    fn from(error: E) -> Self {
        Self::Office(error.into())
    }
}

/// The page, in the name of Ceyx.
pub trait Page: Send + Sync {
    /// Show it, for the task `task`: it says `shown`, whatever it said before. The same again changes nothing.
    fn show(&self, task: TaskIdentifier, shown: Shown) -> Result<(), NotShown>;

    /// End it, and wait until its port is free. One that is not shown is no failure.
    fn hide(&self, task: TaskIdentifier) -> Result<(), NotShown>;

    /// Whether it is shown now.
    fn is_shown(&self) -> bool;
}

/// What a page in memory did, and how its next calls fail.
#[derive(Debug, Default)]
struct Simulated {
    history: Vec<Option<Shown>>,
    failure: Option<NotShown>,
}

impl Simulated {
    fn now(&self) -> Option<Shown> {
        self.history.last().copied().flatten()
    }
}

/// A page in memory, for tests. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedPage(Arc<Mutex<Simulated>>);

impl SimulatedPage {
    fn state(&self) -> MutexGuard<'_, Simulated> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Everything that it showed since the last call, `None` for each time that it ended.
    pub fn history(&self) -> Vec<Option<Shown>> {
        let mut state = self.state();
        let last = state.now();
        std::mem::replace(&mut state.history, last.map(Some).into_iter().collect())
    }

    /// Let every call fail like this, or not any more.
    pub fn fail(&self, failure: Option<NotShown>) {
        self.state().failure = failure;
    }

    fn change(&self, shown: Option<Shown>) -> Result<(), NotShown> {
        let mut state = self.state();
        if let Some(failure) = &state.failure {
            return Err(failure.clone());
        }
        if state.now() != shown {
            state.history.push(shown);
        }
        Ok(())
    }
}

impl Page for SimulatedPage {
    fn show(&self, _: TaskIdentifier, shown: Shown) -> Result<(), NotShown> {
        self.change(Some(shown))
    }

    fn hide(&self, _: TaskIdentifier) -> Result<(), NotShown> {
        self.change(None)
    }

    fn is_shown(&self) -> bool {
        self.state().now().is_some()
    }
}

//! What became of each order (ADM-1.7): its identifier is kept when it arrives, before the lock and before any work, so the
//! same one never does anything twice. It is only in memory, as the sessions are: no order outlives its session.

use crate::problem::Refusal;
use crate::sessions::SessionKey;
use crate::ticket::Key;
use ornis_clock::{Deadline, Monotonic};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long an order is remembered [Default].
const REMEMBERED: Duration = Duration::from_secs(24 * 60 * 60);
/// The most orders that one session gives in that time: a browser never comes near.
const MOST: usize = 4096;
/// How long who sends an order again waits for the first one.
const PATIENCE: Duration = Duration::from_secs(8);

/// How an order is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// It is still being handled.
    Pending,
    /// It was carried out.
    Accepted {
        /// The task that it began.
        task: Option<String>,
        /// Whether it answered something, which is not kept.
        had_answer: bool,
    },
    /// It was answered with this. Nothing changed.
    Refused(Box<Refusal>),
}

struct Known {
    session: SessionKey,
    /// The digest of the order, whole.
    order: Key,
    at: Duration,
    outcome: Outcome,
}

/// What came of the arrival of an order.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// It is the first time.
    New,
    /// It came before, and this is what became of it.
    Again(Outcome),
    /// Its identifier is of another order, or of another session.
    Refused,
    /// The session gave too many.
    TooMany,
}

/// Every order.
pub(crate) struct Orders {
    clock: Arc<dyn Monotonic + Send + Sync>,
    known: Mutex<HashMap<String, Known>>,
    settled: Condvar,
}

impl Orders {
    pub fn new(clock: Arc<dyn Monotonic + Send + Sync>) -> Self {
        Self {
            clock,
            known: Mutex::default(),
            settled: Condvar::new(),
        }
    }

    fn known(&self) -> MutexGuard<'_, HashMap<String, Known>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The order `order` of `session` arrived with the identifier `identifier`. One that is still being handled is waited for.
    pub fn arrive(&self, identifier: &str, session: SessionKey, order: Key) -> Arrival {
        let now = self.clock.elapsed();
        let mut known = self.known();
        known.retain(|_, one| now.saturating_sub(one.at) < REMEMBERED || one.outcome == Outcome::Pending);
        let Some(earlier) = known.get(identifier) else {
            if known.values().filter(|one| one.session == session).count() >= MOST {
                return Arrival::TooMany;
            }
            let new = Known {
                session,
                order,
                at: now,
                outcome: Outcome::Pending,
            };
            known.insert(identifier.to_owned(), new);
            return Arrival::New;
        };
        if earlier.session != session || earlier.order != order {
            return Arrival::Refused;
        }
        Arrival::Again(self.wait(known, identifier))
    }

    /// The outcome of `identifier`, once it has one or the patience of who asks ends.
    fn wait(&self, mut known: MutexGuard<'_, HashMap<String, Known>>, identifier: &str) -> Outcome {
        let end = Deadline::after(PATIENCE);
        loop {
            let outcome = known
                .get(identifier)
                .map_or(Outcome::Pending, |one| one.outcome.clone());
            let Some(left) = end.remaining().filter(|_| outcome == Outcome::Pending) else {
                return outcome;
            };
            let waited = self.settled.wait_timeout(known, left);
            known = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// What became of the order `identifier`.
    pub fn settle(&self, identifier: &str, outcome: Outcome) {
        if let Some(one) = self.known().get_mut(identifier) {
            one.outcome = outcome;
        }
        self.settled.notify_all();
    }

    /// What `session` may know of the order `identifier`: `None` when `ornis` does not know it, and an error when it is of
    /// another session.
    pub fn of(&self, identifier: &str, session: SessionKey) -> Result<Option<Outcome>, Refusal> {
        match self.known().get(identifier) {
            None => Ok(None),
            Some(one) if one.session == session => Ok(Some(one.outcome.clone())),
            Some(_) => Err(Refusal::not_allowed()),
        }
    }
}

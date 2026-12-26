//! What a person sees of the certificates of a public authority, and what they may ask: the console reads it while the
//! watch goes on in its own thread.

use crate::domain::trouble::Trouble;
use crate::network::Waker;
use ornis_catalog::ErrorMessage;
use ornis_certificates::Address;
use ornis_clock::Zone;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// How many times a person may ask for a new order in an hour (NET-3.9, 4).
const MOST_TRIES: usize = 3;
const HOUR: Duration = Duration::from_secs(60 * 60);

#[derive(Default)]
struct Seen {
    troubles: BTreeMap<String, Trouble>,
    tries: Vec<SystemTime>,
    is_asked: bool,
}

/// The troubles of the last look, shared with whoever shows them.
#[derive(Clone, Default)]
pub struct Shown(Arc<Mutex<Seen>>);

impl Shown {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Show `troubles` from now on.
    pub(crate) fn set(&self, troubles: BTreeMap<String, Trouble>) {
        self.seen().troubles = troubles;
    }

    /// Whether a person asked to try again since the last time.
    pub(crate) fn take_again(&self) -> bool {
        std::mem::take(&mut self.seen().is_asked)
    }

    /// Why the certificate of each name does not come, by its name, for the services of `address` and with the times in
    /// `zone`.
    pub fn errors(&self, address: &Address, zone: &Zone) -> BTreeMap<String, ErrorMessage> {
        let seen = self.seen();
        let messages = seen.troubles.iter().filter_map(|(name, trouble)| {
            let message = trouble.message(name, address, zone)?;
            Some((name.clone(), message))
        });
        messages.collect()
    }

    /// "Try again", asked at `now`: whether it is done, because it was not asked 3 times in the last hour. What the
    /// authority said stays.
    pub fn try_again(&self, now: SystemTime, waker: Option<&Waker>) -> bool {
        let mut seen = self.seen();
        // One of a clock that was wrong does not close the door.
        seen.tries.retain(|tried| *tried <= now && now < *tried + HOUR);
        if seen.tries.len() >= MOST_TRIES {
            return false;
        }
        seen.tries.push(now);
        seen.is_asked = true;
        drop(seen);
        if let Some(waker) = waker {
            waker.wake();
        }
        true
    }
}

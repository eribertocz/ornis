//! The sign-ins in progress (ADM-1.4): each is tied to one browser by a cookie of its own, for 10 minutes, and ends once.

use crate::sessions::SessionKey;
use crate::ticket::{Key, Ticket};
use ornis_clock::Monotonic;
use ornis_random::{Randomness, RandomnessError};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// How long one lasts.
pub(crate) const LASTS: Duration = Duration::from_secs(10 * 60);
/// The most at a time: whoever reaches the console may begin one, so over it the oldest ends.
const MOST: usize = 1024;
/// The most of one device, so that one alone does not end those of the others.
const MOST_OF_ONE: usize = 32;

/// Why a person signs in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// To enter; the session that its browser had ends then.
    Enter(Option<SessionKey>),
    /// To confirm this order of this session, and no other (ADM-1.8).
    Confirm {
        /// The session.
        session: SessionKey,
        /// The identifier of the order.
        order: String,
    },
    /// To make another passkey of the person of this session (ADM-5.1), who asked for it at this instant.
    Passkey {
        /// The session.
        session: SessionKey,
        /// When.
        asked: SystemTime,
    },
}

/// One of them.
struct Known<T> {
    at: Duration,
    from: Option<IpAddr>,
    purpose: Purpose,
    state: Key,
    attempt: T,
}

/// Every one, each with what its program compares the return with.
pub(crate) struct Attempts<T> {
    clock: Arc<dyn Monotonic + Send + Sync>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    known: Mutex<HashMap<Key, Known<T>>>,
    /// The sign-ins that were used, by their state: when, and the session that they are of.
    used: Mutex<HashMap<Key, (Duration, SessionKey)>>,
}

impl<T> Attempts<T> {
    pub fn new(clock: Arc<dyn Monotonic + Send + Sync>, randomness: Arc<dyn Randomness + Send + Sync>) -> Self {
        Self {
            clock,
            randomness,
            known: Mutex::default(),
            used: Mutex::default(),
        }
    }

    /// Keep `attempt`, that the device `from` began: the cookie of its browser.
    pub fn begin(
        &self,
        from: Option<IpAddr>,
        purpose: Purpose,
        (state, attempt): (&str, T),
    ) -> Result<Ticket, RandomnessError> {
        let cookie = Ticket::draw(self.randomness.as_ref())?;
        let at = self.clock.elapsed();
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.retain(|_, one| at.saturating_sub(one.at) < LASTS);
        if known.values().filter(|one| one.from == from).count() >= MOST_OF_ONE {
            forget_the_oldest(&mut known, |one| one.from == from);
        }
        if known.len() >= MOST {
            forget_the_oldest(&mut known, |_| true);
        }
        let one = Known {
            at,
            from,
            purpose,
            state: Key::of(state),
            attempt,
        };
        known.insert(cookie.key(), one);
        Ok(cookie)
    }

    /// Why the sign-in of the cookie `cookie` began, when its return says `state` and it still lasts. It stays as it is.
    pub fn purpose(&self, cookie: Option<&str>, state: &str) -> Option<Purpose> {
        let key = Key::of(cookie?);
        let now = self.clock.elapsed();
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let one = known.get(&key).filter(|one| one.state == Key::of(state))?;
        (now.saturating_sub(one.at) < LASTS).then(|| one.purpose.clone())
    }

    /// Take the one of the cookie `cookie`, whose return says `state`: it is good for one use. One with another state is of
    /// another sign-in, and leaves this one as it was: whoever sends a browser here does not end what it began.
    pub fn take(&self, cookie: Option<&str>, state: &str) -> Option<(Purpose, T)> {
        let key = Key::of(cookie?);
        let now = self.clock.elapsed();
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(&key).filter(|one| one.state == Key::of(state))?;
        let one = known.remove(&key)?;
        if let Purpose::Confirm { session, .. } | Purpose::Passkey { session, .. } = one.purpose {
            // Before its order is done: who loads the return again meanwhile finds it.
            self.was_of(state, session);
        }
        (now.saturating_sub(one.at) < LASTS).then_some((one.purpose, one.attempt))
    }
}

impl<T> Attempts<T> {
    /// The sign-in whose return says `state` was used for `session`.
    pub fn was_of(&self, state: &str, session: SessionKey) {
        let now = self.clock.elapsed();
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.retain(|_, (at, _)| now.saturating_sub(*at) < LASTS);
        if used.len() >= MOST
            && let Some(oldest) = used.iter().min_by_key(|(_, (at, _))| *at).map(|(key, _)| *key)
        {
            used.remove(&oldest);
        }
        used.insert(Key::of(state), (now, session));
    }

    /// The session of the sign-in whose return says `state`, when it was used: a browser may load that page again. The state is only
    /// in the address of that browser, and nothing is given for it but the way to the console.
    pub fn session_of(&self, state: &str) -> Option<SessionKey> {
        let now = self.clock.elapsed();
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let (at, session) = used.get(&Key::of(state))?;
        (now.saturating_sub(*at) < LASTS).then_some(*session)
    }
}

/// End the oldest one of those that `is_one` says.
fn forget_the_oldest<T>(known: &mut HashMap<Key, Known<T>>, is_one: impl Fn(&Known<T>) -> bool) {
    let ones = known.iter().filter(|(_, one)| is_one(one));
    let oldest = ones.min_by_key(|(_, one)| one.at).map(|(key, _)| *key);
    oldest.and_then(|oldest| known.remove(&oldest));
}

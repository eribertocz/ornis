//! The sessions of the console (ADM-1.4), only in memory: none outlives the program.

use crate::program::{Call, Person};
use crate::ticket::{Key, Ticket};
use ornis_clock::Monotonic;
use ornis_random::{Randomness, RandomnessError};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// How long a session lives without use [Default].
pub const WITHOUT_USE: Duration = Duration::from_secs(30 * 60);
/// How long it lives in all [Default].
pub const HOURS_IN_ALL: Duration = Duration::from_secs(8 * 60 * 60);
/// How long an order waits for its fresh sign-in, and its answer for the page that takes it [Default].
pub(crate) const WAITS: Duration = Duration::from_secs(5 * 60);
/// How long the way out of the provider is open to who has just signed out.
const LEAVES: Duration = Duration::from_secs(60);
/// How long it is remembered why a session ended.
const REMEMBERED: Duration = Duration::from_secs(24 * 60 * 60);
/// The most sessions at a time. Over it, the one that was used least recently ends.
const MOST: usize = 1024;

/// Which session: what is kept of its cookie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionKey(pub(crate) Key);

/// Why there is no session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gone {
    /// 30 minutes without use.
    Unused,
    /// 8 hours in all, or the token of the provider ended.
    Ended,
    /// There is none.
    Absent,
}

impl Gone {
    /// The word of the document.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Unused => "unused",
            Self::Ended => "ended",
            Self::Absent => "absent",
        }
    }
}

/// An order that waits for a fresh sign-in (ADM-1.8).
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    /// Its identifier.
    pub order: String,
    /// What it does.
    pub call: Call,
    /// When it was given.
    pub asked: SystemTime,
}

/// A session.
#[derive(Clone, Debug)]
pub(crate) struct Session {
    /// The token that every change carries.
    pub token: Ticket,
    /// Who.
    pub person: Person,
    /// The code of its language.
    pub language: String,
    began: Duration,
    used: Duration,
    waiting: Option<(Duration, Waiting)>,
    answer: Option<(Duration, Value)>,
}

/// What a cookie leads to.
enum Place {
    Open(Box<Session>),
    /// It ended for this reason, at this moment.
    Closed(Gone, Duration),
    /// Its person signed out at this moment, and the session of the provider still has to end.
    Leaving(Person, Duration),
}

/// Every session.
pub(crate) struct Sessions {
    clock: Arc<dyn Monotonic + Send + Sync>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    places: Mutex<HashMap<Key, Place>>,
}

impl Session {
    /// Why it is over at `now`.
    fn over(&self, now: Duration) -> Option<Gone> {
        if now.saturating_sub(self.began) >= HOURS_IN_ALL {
            Some(Gone::Ended)
        } else if now.saturating_sub(self.used) >= WITHOUT_USE {
            Some(Gone::Unused)
        } else {
            None
        }
    }

    /// Whether the answer of a confirmed order waits at `now`.
    fn has_answer(&self, now: Duration) -> bool {
        self.answer
            .as_ref()
            .is_some_and(|(at, _)| now.saturating_sub(*at) < WAITS)
    }
}

impl Sessions {
    pub fn new(clock: Arc<dyn Monotonic + Send + Sync>, randomness: Arc<dyn Randomness + Send + Sync>) -> Self {
        Self {
            clock,
            randomness,
            places: Mutex::default(),
        }
    }

    /// The places, where what is over at this moment is closed.
    fn places(&self) -> (MutexGuard<'_, HashMap<Key, Place>>, Duration) {
        let mut places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self.clock.elapsed();
        places.retain(|_, place| {
            if let Place::Open(session) = place
                && let Some(gone) = session.over(now)
            {
                *place = Place::Closed(gone, now);
            }
            match place {
                Place::Open(_) => true,
                Place::Closed(_, at) => now.saturating_sub(*at) < REMEMBERED,
                Place::Leaving(_, at) => now.saturating_sub(*at) < LEAVES,
            }
        });
        (places, now)
    }

    /// Open a session of `person`, whose language is `language`: its cookie, which nobody else ever has.
    pub fn open(&self, person: Person, language: String) -> Result<Ticket, RandomnessError> {
        let randomness = self.randomness.as_ref();
        let (cookie, token) = (Ticket::draw(randomness)?, Ticket::draw(randomness)?);
        let (mut places, now) = self.places();
        make_room(&mut places);
        let session = Session {
            token,
            person,
            language,
            began: now,
            used: now,
            waiting: None,
            answer: None,
        };
        places.insert(cookie.key(), Place::Open(Box::new(session)));
        Ok(cookie)
    }

    /// The session of the cookie `cookie`. Finding it is no use of it.
    pub fn find(&self, cookie: Option<&str>) -> Result<(SessionKey, Session), Gone> {
        let key = SessionKey(Key::of(cookie.ok_or(Gone::Absent)?));
        self.get(key).map(|session| (key, session))
    }

    /// The session `key` as it is now.
    pub fn get(&self, key: SessionKey) -> Result<Session, Gone> {
        match self.places().0.get(&key.0) {
            Some(Place::Open(session)) => Ok(session.as_ref().clone()),
            Some(Place::Closed(gone, _)) => Err(*gone),
            Some(Place::Leaving(..)) | None => Err(Gone::Absent),
        }
    }

    /// Do `change` in the session `key`, at this moment; `None` when it is over.
    fn change<T>(&self, key: SessionKey, change: impl FnOnce(&mut Session, Duration) -> T) -> Option<T> {
        let (mut places, now) = self.places();
        match places.get_mut(&key.0) {
            Some(Place::Open(session)) => Some(change(session, now)),
            _ => None,
        }
    }

    /// The person used it now.
    pub fn is_used(&self, key: SessionKey) {
        self.change(key, |session, now| session.used = now);
    }

    /// The person is now `person`.
    pub fn is_now(&self, key: SessionKey, person: Person) {
        self.change(key, |session, _| session.person = person);
    }

    /// The person chose `language`.
    pub fn speak(&self, key: SessionKey, language: String) {
        self.change(key, |session, _| session.language = language);
    }

    /// Keep `waiting` in the place of any order that waited (ADM-1.8).
    pub fn wait(&self, key: SessionKey, waiting: Waiting) {
        self.change(key, |session, now| session.waiting = Some((now, waiting)));
    }

    /// The order that waits.
    pub fn waiting(&self, key: SessionKey) -> Option<Waiting> {
        let waiting = |session: &mut Session, now: Duration| {
            let waiting = session.waiting.as_ref();
            waiting
                .filter(|(at, _)| now.saturating_sub(*at) < WAITS)
                .map(|(_, waiting)| waiting.clone())
        };
        self.change(key, waiting).flatten()
    }

    /// Take the order `order`, when it still waits: from then on it does not.
    pub fn take_waiting(&self, key: SessionKey, order: &str) -> Option<Waiting> {
        let waiting = self.waiting(key).filter(|waiting| waiting.order == order)?;
        // Another return may have taken it meanwhile.
        let taken = self.change(key, |session, _| {
            let is_it = session
                .waiting
                .as_ref()
                .is_some_and(|(_, waiting)| waiting.order == order);
            is_it.then(|| session.waiting = None).is_some()
        });
        taken.unwrap_or_default().then_some(waiting)
    }

    /// Keep the answer of the order that was confirmed, until its page takes it.
    pub fn keep_answer(&self, key: SessionKey, answer: Value) {
        self.change(key, |session, now| session.answer = Some((now, answer)));
    }

    /// Whether such an answer waits.
    pub fn has_answer(&self, key: SessionKey) -> bool {
        self.change(key, |session, now| session.has_answer(now))
            .unwrap_or_default()
    }

    /// Take it: it is given once.
    pub fn take_answer(&self, key: SessionKey) -> Option<Value> {
        let take = |session: &mut Session, now: Duration| {
            let waits = session.has_answer(now);
            session.answer.take().filter(|_| waits).map(|(_, answer)| answer)
        };
        self.change(key, take).flatten()
    }

    /// End the session `key` because of `gone`.
    pub fn end(&self, key: SessionKey, gone: Gone) {
        let (mut places, now) = self.places();
        if let Some(place) = places.get_mut(&key.0) {
            *place = Place::Closed(gone, now);
        }
    }

    /// End the session `key`, whose person signs out: the cookie of its way out of the provider.
    pub fn leave(&self, key: SessionKey) -> Option<Ticket> {
        let way = Ticket::draw(self.randomness.as_ref());
        let (mut places, now) = self.places();
        let Some(Place::Open(session)) = places.remove(&key.0) else {
            return None;
        };
        // Without a way out the session is over all the same.
        let way = way.ok()?;
        places.insert(way.key(), Place::Leaving(session.person, now));
        Some(way)
    }

    /// Who has just signed out with the cookie `cookie`, once.
    pub fn take_leaving(&self, cookie: Option<&str>) -> Option<Person> {
        let key = Key::of(cookie?);
        let (mut places, _) = self.places();
        if !matches!(places.get(&key), Some(Place::Leaving(..))) {
            return None;
        }
        match places.remove(&key) {
            Some(Place::Leaving(person, _)) => Some(person),
            _ => None,
        }
    }
}

/// End the session that was used least recently, when there are too many.
fn make_room(places: &mut HashMap<Key, Place>) {
    let used = |place: &Place| match place {
        Place::Open(session) => session.used,
        Place::Closed(_, at) | Place::Leaving(_, at) => *at,
    };
    while places.len() >= MOST {
        let oldest = places.iter().min_by_key(|(_, place)| used(place)).map(|(key, _)| *key);
        let Some(oldest) = oldest else { return };
        places.remove(&oldest);
    }
}

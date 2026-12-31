//! The sessions of the console (ADM-1.4), only in memory: none outlives the program.

use crate::program::{Call, Person};
use crate::ticket::{Key, Ticket};
use ornis_clock::Monotonic;
use ornis_random::{Randomness, RandomnessError};
use serde_json::Value;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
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
/// The most sessions at a time. Over it, what is remembered of one that ended goes, and then the one that was used least recently.
const MOST: usize = 1024;
/// The most of one person: whoever can sign in ends only its own with many of them.
const MOST_OF_ONE: usize = 16;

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

/// What a request needs of a session. What waits in it stays there.
#[derive(Clone, Debug)]
pub(crate) struct Seen {
    /// The token that every change carries.
    pub token: Ticket,
    /// Who.
    pub person: Person,
}

/// A session.
struct Session {
    seen: Seen,
    /// When its person signed in at the provider the last time, by the clock of the provider.
    signed_in: Option<SystemTime>,
    /// The device that used it the last time.
    from: Option<IpAddr>,
    began: Duration,
    used: Duration,
    /// The number of that use among those of every session: two of one instant have an order all the same.
    turn: u64,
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
    uses: AtomicU64,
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

    /// Take away what has waited for too long at `now`: it may be a one-time link or a key.
    fn forget(&mut self, now: Duration) {
        let is_late = |at: Duration| now.saturating_sub(at) >= WAITS;
        self.waiting.take_if(|(at, _)| is_late(*at));
        self.answer.take_if(|(at, _)| is_late(*at));
    }

    fn is_of(&self, person: &Person) -> bool {
        (&self.seen.person.issuer, &self.seen.person.subject) == (&person.issuer, &person.subject)
    }
}

impl Sessions {
    pub fn new(clock: Arc<dyn Monotonic + Send + Sync>, randomness: Arc<dyn Randomness + Send + Sync>) -> Self {
        Self {
            clock,
            randomness,
            places: Mutex::default(),
            uses: AtomicU64::default(),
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
            if let Place::Open(session) = place {
                session.forget(now);
            }
            match place {
                Place::Open(_) => true,
                Place::Closed(_, at) => now.saturating_sub(*at) < REMEMBERED,
                Place::Leaving(_, at) => now.saturating_sub(*at) < LEAVES,
            }
        });
        (places, now)
    }

    /// Open a session of `person`: its cookie, which nobody else ever has.
    ///
    /// `signed_in` is when it signed in, by the clock of its provider.
    pub fn open(&self, person: Person, signed_in: Option<SystemTime>) -> Result<Ticket, RandomnessError> {
        let randomness = self.randomness.as_ref();
        let (cookie, token) = (Ticket::draw(randomness)?, Ticket::draw(randomness)?);
        let (mut places, now) = self.places();
        make_room(&mut places, &person);
        let session = Session {
            seen: Seen { token, person },
            signed_in,
            from: None,
            began: now,
            used: now,
            turn: self.uses.fetch_add(1, Ordering::SeqCst),
            waiting: None,
            answer: None,
        };
        places.insert(cookie.key(), Place::Open(Box::new(session)));
        Ok(cookie)
    }

    /// The session of the cookie `cookie`. Finding it is no use of it.
    pub fn find(&self, cookie: Option<&str>) -> Result<(SessionKey, Seen), Gone> {
        let key = SessionKey(Key::of(cookie.ok_or(Gone::Absent)?));
        self.get(key).map(|session| (key, session))
    }

    /// The session `key` as it is now.
    pub fn get(&self, key: SessionKey) -> Result<Seen, Gone> {
        match self.places().0.get(&key.0) {
            Some(Place::Open(session)) => Ok(session.seen.clone()),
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

    /// The person used it now, with the device `from`.
    pub fn is_used(&self, key: SessionKey, from: Option<IpAddr>) {
        let turn = self.uses.fetch_add(1, Ordering::SeqCst);
        self.change(key, |session, now| {
            (session.used, session.turn, session.from) = (now, turn, from);
        });
    }

    /// Whether it still is.
    pub fn lasts(&self, key: SessionKey) -> bool {
        matches!(self.places().0.get(&key.0), Some(Place::Open(_)))
    }

    /// Whether the cookie `cookie` is of somebody with a role.
    pub fn works(&self, cookie: Option<&str>) -> bool {
        self.find(cookie).is_ok_and(|(_, seen)| !seen.person.roles.is_empty())
    }

    /// Whether somebody with a role uses the device `from`.
    pub fn is_known(&self, from: IpAddr) -> bool {
        self.places().0.values().any(|place| {
            matches!(place, Place::Open(session) if session.from == Some(from) && !session.seen.person.roles.is_empty())
        })
    }

    /// The moment of now, on the clock of the sessions.
    pub fn now(&self) -> Duration {
        self.clock.elapsed()
    }

    /// Take away what nobody may have any more, without waiting for a request.
    pub fn forget(&self) {
        let _forgotten = self.places();
    }

    /// The person signed in at the provider again, at `instant`: whether that is later than the time before. Both are of the
    /// clock of the provider, so no difference between the clocks matters (ADM-1.8).
    pub fn signs_in_again(&self, key: SessionKey, instant: SystemTime) -> bool {
        let again = |session: &mut Session, _: Duration| {
            let is_later = session.signed_in.is_none_or(|before| instant > before);
            if is_later {
                session.signed_in = Some(instant);
            }
            is_later
        };
        self.change(key, again).unwrap_or_default()
    }

    /// The person is now `person`.
    pub fn is_now(&self, key: SessionKey, person: Person) {
        self.change(key, |session, _| session.seen.person = person);
    }

    /// Keep `waiting` in the place of any order that waited (ADM-1.8).
    pub fn wait(&self, key: SessionKey, waiting: Waiting) {
        self.change(key, |session, now| session.waiting = Some((now, waiting)));
    }

    /// The order that waits.
    pub fn waiting(&self, key: SessionKey) -> Option<Waiting> {
        let waiting = |session: &mut Session, _: Duration| session.waiting.as_ref().map(|(_, waiting)| waiting.clone());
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
        self.change(key, |session, _| session.answer.is_some())
            .unwrap_or_default()
    }

    /// Take it: it is given once.
    pub fn take_answer(&self, key: SessionKey) -> Option<Value> {
        let take = |session: &mut Session, _: Duration| session.answer.take();
        self.change(key, take).flatten().map(|(_, answer)| answer)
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
        places.insert(way.key(), Place::Leaving(session.seen.person, now));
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

/// Make room for one more session, of `person`: its own that was used least recently ends when it has too many; and when all of
/// them are too many, what is remembered of one that ended goes before any that is open.
fn make_room(places: &mut HashMap<Key, Place>, person: &Person) {
    let used = |place: &Place| match place {
        Place::Open(session) => (true, session.used, session.turn),
        Place::Closed(_, at) | Place::Leaving(_, at) => (false, *at, 0),
    };
    let own = |place: &Place| matches!(place, Place::Open(session) if session.is_of(person));
    while places.values().filter(|place| own(place)).count() >= MOST_OF_ONE {
        remove_first(places, |place| own(place).then(|| used(place)));
    }
    while places.len() >= MOST {
        remove_first(places, |place| Some(used(place)));
    }
}

/// Remove the first of `places` in the order that `order` gives; those without one stay.
fn remove_first<T: Ord>(places: &mut HashMap<Key, Place>, order: impl Fn(&Place) -> Option<T>) {
    let ordered = places.iter().filter_map(|(key, place)| Some((order(place)?, *key)));
    if let Some((_, first)) = ordered.min_by(|(one, _), (other, _)| one.cmp(other)) {
        places.remove(&first);
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, Sessions, WAITS};
    use crate::program::Person;
    use crate::sessions::SessionKey;
    use ornis_clock::{Clock, FixedClock, ManualClock};
    use ornis_random::CountingRandomness;
    use serde_json::json;
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn pri_6_what_is_given_once_leaves_the_memory_after_5_minutes_though_nobody_asks() {
        let clock = ManualClock::at(FixedClock::at_unix_seconds(1).now());
        let sessions = Sessions::new(Arc::new(clock.clone()), Arc::new(CountingRandomness::starting_at(0)));
        let person = Person {
            issuer: "a".to_owned(),
            subject: "b".to_owned(),
            name: "c".to_owned(),
            roles: Vec::new(),
            session: None,
            held: None,
        };
        let Ok(cookie) = sessions.open(person, None) else {
            return assert!(sessions.now().is_zero(), "it opens");
        };
        sessions.keep_answer(SessionKey(cookie.key()), json!({ "link": "one-time" }));
        let is_there = || {
            let places = sessions.places.lock();
            places.is_ok_and(|places| {
                let mut all = places.values();
                all.any(|place| matches!(place, Place::Open(session) if session.answer.is_some()))
            })
        };
        clock.advance(WAITS.saturating_sub(Duration::from_secs(1)));
        sessions.forget();
        assert!(is_there());
        clock.advance(Duration::from_secs(1));
        sessions.forget();
        assert!(!is_there());
    }
}

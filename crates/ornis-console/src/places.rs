//! The places of what waits for the provider (ADM-1.4). They are fewer than what answers everybody, so that nobody keeps those
//! who work waiting while the provider is slow.

use crate::sessions::SessionKey;
use ornis_clock::Deadline;
use std::net::IpAddr;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The most that wait for the provider at a time, and the most that wait for one of these places.
const MOST: usize = 8;
/// The most places of one, so that one alone leaves some to the others.
const MOST_OF_ONE: usize = 2;
/// The most of one that wait for a place: several persons may be behind one device.
const MOST_WAITING_OF_ONE: usize = 4;

/// Who has a place, or waits for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Who {
    /// A device, whose person has no session yet.
    Device(Option<IpAddr>),
    /// A session, whose person confirms an order.
    Session(SessionKey),
}

#[derive(Default)]
struct Line {
    taken: Vec<Who>,
    waiting: Vec<Who>,
}

/// The places of one kind.
#[derive(Default)]
pub(crate) struct Places {
    line: Mutex<Line>,
    freed: Condvar,
}

/// One of them, until its answer.
pub(crate) struct Place<'a>(&'a Places, Who);

fn count(all: &[Who], who: Who) -> usize {
    all.iter().filter(|one| **one == who).count()
}

fn remove(all: &mut Vec<Who>, who: Who) {
    if let Some(place) = all.iter().position(|one| *one == who) {
        all.swap_remove(place);
    }
}

impl Line {
    /// Give a place to `who`, when there is one.
    fn give(&mut self, who: Who) -> bool {
        let is_free = self.taken.len() < MOST && count(&self.taken, who) < MOST_OF_ONE;
        if is_free {
            self.taken.push(who);
        }
        is_free
    }
}

impl Places {
    fn line(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for `who`, when there is one now.
    pub fn take(&self, who: Who) -> Option<Place<'_>> {
        self.line().give(who).then(|| Place(self, who))
    }

    /// A place for `who`, that waits for one until `patience` ends, unless too many wait already.
    pub fn wait(&self, who: Who, patience: Duration) -> Option<Place<'_>> {
        let end = Deadline::after(patience);
        let mut line = self.line();
        if line.give(who) {
            return Some(Place(self, who));
        }
        if line.waiting.len() >= MOST || count(&line.waiting, who) >= MOST_WAITING_OF_ONE {
            return None;
        }
        line.waiting.push(who);
        let mut is_given = false;
        while let Some(left) = end.remaining().filter(|_| !is_given) {
            line = self
                .freed
                .wait_timeout(line, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            is_given = line.give(who);
        }
        remove(&mut line.waiting, who);
        is_given.then(|| Place(self, who))
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        remove(&mut self.0.line().taken, self.1);
        self.0.freed.notify_all();
    }
}

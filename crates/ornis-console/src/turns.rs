//! How many requests of one person are answered at a time, so that one that waits for its provider leaves threads to the others
//! (ADM-1.4). The console of a program needs more threads than [`IN_ALL`], for those that have no session yet.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// The most of one person at a time, however many sessions it has: as many as the connections that a browser opens.
const MOST: usize = 6;
/// The most of all of them.
const IN_ALL: usize = 24;

/// The issuer and the subject of a person.
pub(crate) type Identity = (String, String);

type Counted = Arc<Mutex<HashMap<Identity, usize>>>;

/// The requests that are being answered now.
#[derive(Default)]
pub(crate) struct Turns(Counted);

/// The turn of one request, until its answer.
pub(crate) struct Turn(Option<(Counted, Identity)>);

impl Turns {
    /// A turn for `person`; what has none waits in the places of the sign-ins. `None` when the person, or all of them, have
    /// too many.
    pub fn take(&self, person: Option<Identity>) -> Option<Turn> {
        let Some(person) = person else {
            return Some(Turn(None));
        };
        let mut counted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let all: usize = counted.values().sum();
        let own = counted.get(&person).copied().unwrap_or_default();
        if all >= IN_ALL || own >= MOST {
            return None;
        }
        counted.insert(person.clone(), own + 1);
        Some(Turn(Some((self.0.clone(), person))))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let Some((counted, person)) = &self.0 else { return };
        let mut counted = counted.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = counted.get_mut(person) {
            *count -= 1;
            if *count == 0 {
                counted.remove(person);
            }
        }
    }
}

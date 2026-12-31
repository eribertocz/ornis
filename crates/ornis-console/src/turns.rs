//! How many requests of one session are answered at a time, so that one that waits for its provider leaves threads to the others.

use crate::sessions::SessionKey;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// The most of one session at a time: as many as the connections that a browser opens.
const MOST: usize = 6;

type Counted = Arc<Mutex<HashMap<SessionKey, usize>>>;

/// The requests that are being answered now.
#[derive(Default)]
pub(crate) struct Turns(Counted);

/// The turn of one request, until its answer.
pub(crate) struct Turn(Option<(Counted, SessionKey)>);

impl Turns {
    /// A turn for `session`; what has none waits in the places of the sign-ins. `None` when the session has too many.
    pub fn take(&self, session: Option<SessionKey>) -> Option<Turn> {
        let Some(session) = session else {
            return Some(Turn(None));
        };
        let mut counted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let count = counted.entry(session).or_default();
        (*count < MOST).then(|| *count += 1)?;
        Some(Turn(Some((self.0.clone(), session))))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let Some((counted, session)) = &self.0 else { return };
        let mut counted = counted.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = counted.get_mut(session) {
            *count -= 1;
            if *count == 0 {
                counted.remove(session);
            }
        }
    }
}

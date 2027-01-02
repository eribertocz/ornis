//! Which archive an order meant when it was given (ADM-1.8): while its person confirms it, a restore of somebody else may make another
//! one, and then nothing is done.

use super::behind::Shown;
use crate::restore::Source;
use ornis_console::{Call, Refusal};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// How many orders are remembered: each session has one that waits.
const REMEMBERED: usize = 64;

/// The last orders, each by its identifier, and their archives.
#[derive(Default)]
pub(super) struct Meant(Mutex<VecDeque<(String, Source)>>);

impl Meant {
    fn known(&self) -> MutexGuard<'_, VecDeque<(String, Source)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Shown {
    /// The order `call`, which waits for its confirmation, is about `archive`.
    pub(super) fn means(&self, call: &Call, archive: &Source) {
        let identifier = call.identifier.to_string();
        let mut known = self.meant.known();
        known.retain(|(order, _)| *order != identifier);
        if known.len() == REMEMBERED {
            known.pop_front();
        }
        known.push_back((identifier, archive.clone()));
    }

    /// Whether `archive` is the one that the confirmed order `call` was about.
    pub(super) fn is_meant(&self, call: &Call, archive: &Source) -> Result<(), Refusal> {
        let identifier = call.identifier.to_string();
        let mut known = self.meant.known();
        let place = known.iter().position(|(order, _)| *order == identifier);
        let meant = place.and_then(|place| known.remove(place));
        let is_it = meant.is_some_and(|(_, meant)| meant == *archive);
        is_it.then_some(()).ok_or(Refusal::absent())
    }
}

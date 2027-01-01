//! What a restore asks the session that drives it, before the services open (BKP-5.6).

use ornis_access::{People, Subject};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What is waited for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaitsFor {
    /// Nobody knows what was taken away after the backup: a person reads who these are and which role each has.
    People(People),
    /// No active administrator would be left: a person names one of these, or creates one.
    Administrator(People),
}

/// What a person answered, only in the memory: after a cut it is asked again.
#[derive(Default)]
struct Known {
    asked: Option<WaitsFor>,
    has_confirmed_people: bool,
    /// Whom a person took off the list.
    taken_off: Vec<Subject>,
    /// Whether a person answered since who drives the restore looked the last time.
    was_answered: bool,
    named: Option<Subject>,
    created: Option<Subject>,
}

/// The question and its answers. Its copies are the same.
#[derive(Clone, Default)]
pub struct Waits {
    known: Arc<Mutex<Known>>,
    creating: Arc<Mutex<()>>,
}

impl Waits {
    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the restore waits for now.
    pub fn now(&self) -> Option<WaitsFor> {
        self.known().asked.clone()
    }

    pub(super) fn ask(&self, asked: Option<WaitsFor>) {
        self.known().asked = asked;
    }

    /// The people of the list are those that have to be there, but for those `taken_off`.
    pub(super) fn confirm_people(&self, taken_off: Vec<Subject>) {
        let mut known = self.known();
        (known.has_confirmed_people, known.was_answered, known.taken_off) = (true, true, taken_off);
    }

    pub(super) fn taken_off(&self) -> Vec<Subject> {
        self.known().taken_off.clone()
    }

    /// Whether a person answered since the last time that this was asked.
    pub(super) fn take_answered(&self) -> bool {
        std::mem::take(&mut self.known().was_answered)
    }

    pub(super) fn has_confirmed_people(&self) -> bool {
        self.known().has_confirmed_people
    }

    /// Name `subject` an administrator.
    pub(super) fn name(&self, subject: Subject) {
        let mut known = self.known();
        (known.named, known.was_answered) = (Some(subject), true);
    }

    pub(super) fn named(&self) -> Option<Subject> {
        self.known().named.clone()
    }

    /// Nobody else creates an administrator while the result is kept.
    pub(super) fn creating(&self) -> MutexGuard<'_, ()> {
        self.creating.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `subject` was created, and is an administrator once its passkey exists; with `None`, the one that was created is no more.
    pub(super) fn create(&self, subject: Option<Subject>) {
        self.known().created = subject;
    }

    pub(super) fn created(&self) -> Option<Subject> {
        self.known().created.clone()
    }

    /// Another restore begins, or this one ended.
    pub(super) fn clear(&self) {
        *self.known() = Known::default();
    }
}

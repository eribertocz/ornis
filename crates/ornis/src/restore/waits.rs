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
    named: Option<Subject>,
    created: Option<Subject>,
}

/// The question and its answers. Its copies are the same.
#[derive(Clone, Default)]
pub struct Waits(Arc<Mutex<Known>>);

impl Waits {
    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the restore waits for now.
    pub fn now(&self) -> Option<WaitsFor> {
        self.known().asked.clone()
    }

    pub(super) fn ask(&self, asked: Option<WaitsFor>) {
        self.known().asked = asked;
    }

    /// The people of the list are those that have to be there.
    pub(super) fn confirm_people(&self) {
        self.known().has_confirmed_people = true;
    }

    pub(super) fn has_confirmed_people(&self) -> bool {
        self.known().has_confirmed_people
    }

    /// Name `subject` an administrator.
    pub(super) fn name(&self, subject: Subject) {
        self.known().named = Some(subject);
    }

    pub(super) fn named(&self) -> Option<Subject> {
        self.known().named.clone()
    }

    /// `subject` was created, and is an administrator once its passkey exists.
    pub(super) fn create(&self, subject: Subject) {
        self.known().created = Some(subject);
    }

    pub(super) fn created(&self) -> Option<Subject> {
        self.known().created.clone()
    }

    /// Another restore begins, or this one ended.
    pub(super) fn clear(&self) {
        *self.known() = Known::default();
    }
}

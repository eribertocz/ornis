//! What a restore asks the session that drives it, and the answers (BKP-5.6).

use super::restores::{NotRestored, Restored, Restores};
use super::waits::WaitsFor;
use crate::identity::{PeopleError, ProviderPage};
use ornis_access::Subject;
use ornis_task::Assistants;

impl Restores {
    /// What the restore waits for a person to say.
    pub fn waits_for(&self) -> Option<WaitsFor> {
        self.waits.now()
    }

    /// Whether an administrator was created whose passkey does not exist yet.
    pub fn is_registering(&self) -> bool {
        self.waits.now().is_some() && self.waits.created().is_some()
    }

    /// Whether a person answered since the last time that this was asked.
    pub(super) fn was_answered(&self) -> bool {
        self.waits.take_answered()
    }

    /// The people of the list are those that have to be there, but for those `taken_off`, whom nobody else may be: the session that
    /// drives the restore said it, and who drives it goes on at once. `None` when it does not wait for that.
    pub fn answer_people(&self, taken_off: Vec<Subject>) -> Option<()> {
        let WaitsFor::People(people) = self.waits.now()? else {
            return None;
        };
        let is_known = |subject: &Subject| people.person(subject).is_some_and(|person| !person.is_removed);
        taken_off.iter().all(is_known).then_some(())?;
        self.waits.confirm_people(taken_off);
        Some(())
    }

    /// The same, and go on with it here.
    pub fn confirm_people(
        &self,
        assistants: &dyn Assistants,
        taken_off: Vec<Subject>,
    ) -> Option<Result<Restored, NotRestored>> {
        self.answer_people(taken_off)?;
        self.go_on(assistants)
    }

    /// `subject`, who can sign in, is an administrator from now on, because nobody else would be left. `None` when the restore does
    /// not wait for that, or that person is not in its list.
    pub fn answer_administrator(&self, subject: &Subject) -> Option<()> {
        let WaitsFor::Administrator(people) = self.waits.now()? else {
            return None;
        };
        // What the restore itself would refuse is no answer.
        let mut tried = people.clone();
        tried.name_after_restore(subject).then_some(())?;
        self.waits.name(subject.clone());
        Some(())
    }

    /// Name `subject` an administrator, because nobody else would be left.
    pub fn name_administrator(
        &self,
        assistants: &dyn Assistants,
        subject: &Subject,
    ) -> Option<Result<Restored, NotRestored>> {
        self.answer_administrator(subject)?;
        self.go_on(assistants)
    }

    /// Create the administrator `name`, because nobody else would be left: the page of the provider where it makes its
    /// passkey. Once it exists the restore goes on. Asked again, the one that has no passkey yet goes, so that one is left.
    pub fn create_administrator(&self, name: &str) -> Option<Result<ProviderPage, PeopleError>> {
        matches!(self.waits.now()?, WaitsFor::Administrator(_)).then_some(())?;
        let restoring = self.current().clone()?;
        let reopened = restoring.reopened().ok()??;
        let _creating = self.waits.creating();
        if let Some(before) = self.waits.created() {
            match reopened
                .people
                .take_back_administrator(restoring.actor.clone(), &before)
            {
                Ok(true) => self.waits.create(None),
                // It has its passkey: the restore goes on with it.
                Ok(false) => return None,
                Err(error) => return Some(Err(error)),
            }
        }
        let created = reopened.people.create_administrator(restoring.actor.clone(), name);
        Some(created.map(|(subject, page)| {
            self.waits.create(Some(subject));
            page
        }))
    }
}

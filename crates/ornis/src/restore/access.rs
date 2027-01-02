//! What a restore never returns (BKP-5.6): sessions, links, and what was taken from a person or changed of a key after the
//! backup. It is done while the provider answers only this computer.

use super::after::{After, OfPeople};
use super::doors::{FAILED, Reopened, failed};
use super::putting::Restoring;
use super::waits::WaitsFor;
use crate::rotation::{ClientSecrets, EndSessions, SigningKey};
use ornis_access::{People, Subject, Taken};
use ornis_clock::instant;
use ornis_durable::{FileName, replace};
use ornis_key_rotation::{Changed, Finished};
use ornis_one_time_link::LINKS_FILE;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Entry, NewEntry, Target, TargetMember};
use ornis_task::Failure;
use std::sync::PoisonError;

impl Restoring {
    /// Take away what a restore never returns, and ask a person what nobody else knows. The same again brings the same end.
    pub fn take_access(&self, task: TaskIdentifier) -> Result<(), Failure> {
        self.waits.ask(None);
        if self.known().after.is_none() {
            // A cut came between: whatever of the people and of the keys was done is of the state that is put again.
            self.put(task)?;
            self.prepare_address(task)?;
        }
        let Some(reopened) = self.reopened()? else {
            return Ok(());
        };
        let after = self.known().after.clone().ok_or(FAILED)?;
        reopened.keys.prepare(task).map_err(failed)?;
        if !self.known().has_ended {
            reopened.people.end_what_was_open().map_err(failed)?;
            self.carry_link()?;
            self.known().has_ended = true;
        }
        self.take_from_people(task, &reopened, &after)?;
        EndSessions(reopened.keys.clone()).finish(task).map_err(failed)?;
        if after.has_rotated() && !self.known().has_rotated {
            self.rotate_again(task, &reopened)?;
            self.known().has_rotated = true;
        }
        Ok(())
    }

    /// Take again what the record says that was taken from each person, once a person said what is missing.
    fn take_from_people(&self, task: TaskIdentifier, reopened: &Reopened, after: &After) -> Result<(), Failure> {
        let shared = reopened.people.shared();
        let people = shared.file.now();
        let after = match after {
            After::Known(entries) => OfPeople::of(entries, people.issuer()),
            After::Unknown if self.waits.has_confirmed_people() => OfPeople::off_the_list(self.waits.taken_off()),
            After::Unknown => return Err(self.wait_for(WaitsFor::People(people))),
        };
        let taken = after.taken();
        let named = self.waits.named();
        let left = |people: &mut People| take(people, &taken, named.as_ref());
        let people_before = people.clone();
        let mut left_people = people;
        left(&mut left_people);
        if left_people.active_administrators() == 0
            && let Some(created) = self.waits.created()
        {
            // Its passkey may exist since the last time.
            reopened.people.admit(&created).map_err(failed)?;
            left_people = shared.file.now();
            left(&mut left_people);
        }
        if left_people.active_administrators() == 0 {
            // What the record takes is taken once somebody else is there.
            return Err(self.wait_for(WaitsFor::Administrator(left_people)));
        }
        self.record_answers(task, &people_before)?;
        shared.file.change(left)?;
        let restored = shared.file.now();
        self.known().not_given = after.not_given(&restored);
        let mut unsettled = restored.unsettled();
        unsettled.try_for_each(|person| shared.tell(&person.subject).map_err(failed))
    }

    /// Say in the record what the session that drives this answered, before anything of it is done (ADM-1.4, BKP-5.6): whom it took
    /// off the list or that it kept the list as it is, and whom it named an administrator. What is so already has its entry, also after
    /// a cut.
    fn record_answers(&self, task: TaskIdentifier, people: &People) -> Result<(), Failure> {
        let target = |subject: &Subject| {
            Target::new()
                .with(TargetMember::Issuer, people.issuer())
                .with(TargetMember::Subject, subject.as_str())
        };
        let taken_off = self.waits.taken_off();
        let deactivated = taken_off.iter().filter_map(|subject| {
            let person = people.person(subject)?;
            let is_open = !person.is_deactivated && !person.is_removed;
            is_open.then(|| {
                (
                    Action::PersonDeactivated,
                    target(subject).with(TargetMember::Role, person.role.key()),
                )
            })
        });
        let named = self.waits.named().and_then(|subject| {
            let mut changed = people.clone();
            changed.name_after_restore(&subject).then_some(())?;
            let (old, new) = (people.person(&subject)?.role, changed.person(&subject)?.role);
            let of_role = target(&subject)
                .with(TargetMember::Old, old.key())
                .with(TargetMember::New, new.key());
            (old != new).then_some((Action::RoleChanged, of_role))
        });
        let is_kept = self.waits.has_confirmed_people() && taken_off.is_empty() && !self.has_reviewed(task)?;
        let reviewed = is_kept.then(|| (Action::AdministratorsReviewed, Target::new()));
        for (action, target) in reviewed.into_iter().chain(deactivated).chain(named) {
            let entry = NewEntry {
                actor: self.actor.clone(),
                action,
                target,
                task,
            };
            let mut record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
            let written = record.append(self.engine.clock.as_ref(), entry);
            written.map_err(|error| error.0)?;
        }
        Ok(())
    }

    /// Whether the record says already that the list was kept in `task`.
    fn has_reviewed(&self, task: TaskIdentifier) -> Result<bool, Failure> {
        let record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let entries = record.read(1, usize::MAX).map_err(|error| error.0)?;
        let is_it = |entry: &Entry| entry.task == task && entry.action.known() == Some(Action::AdministratorsReviewed);
        Ok(entries.iter().any(is_it))
    }

    /// Every link of the backup is void: the one with which a person drives this restore goes on (BKP-5.6).
    fn carry_link(&self) -> Result<(), Failure> {
        let Some(link) = &self.link else { return Ok(()) };
        let name = FileName::new(LINKS_FILE).ok_or(FAILED)?;
        let content = self.doors.state.read(&name)?;
        let mut links = match content {
            Some(content) => serde_json::from_slice::<serde_json::Value>(&content).map_err(failed)?,
            None => serde_json::json!({ "version": 1, "seen": instant::written(link.created), "links": [] }),
        };
        let list = links
            .get_mut("links")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or(FAILED)?;
        let link = serde_json::to_value(link).map_err(failed)?;
        list.retain(|known| known.get("digest") != link.get("digest"));
        list.push(link);
        let bytes = serde_json::to_vec(&links).map_err(failed)?;
        Ok(replace(self.doors.state.as_ref(), &name, &bytes)?)
    }

    fn wait_for(&self, asked: WaitsFor) -> Failure {
        self.waits.ask(Some(asked));
        FAILED
    }

    /// Rotate again what came back with the state: the secret of every client, and the key that signs the tokens.
    fn rotate_again(&self, task: TaskIdentifier, reopened: &Reopened) -> Result<(), Failure> {
        let keys = &reopened.keys;
        let secrets = ClientSecrets(keys.clone());
        secrets.change(task).map_err(failed)?;
        secrets.verify(task).map_err(failed)?;
        secrets.keep(task).map_err(failed)?;
        let before = Some(keys.run.published_keys().map_err(failed)?);
        let signing = SigningKey {
            keys: keys.clone(),
            before,
        };
        signing.finish(task).map_err(failed)?;
        EndSessions(keys.clone()).finish(task).map_err(failed)
    }
}

/// Take `taken` from `people`, and then name whom the session chose.
fn take(people: &mut People, taken: &[(Subject, Taken)], named: Option<&Subject>) {
    people.take_again(taken);
    if let Some(named) = named {
        let _is_one = people.name_after_restore(named);
    }
}

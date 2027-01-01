//! What an administrator changes in "People and roles" (ACS-6.1).

use crate::identity::assistant::{PERSON_TASK, PersonChange};
use crate::identity::confirming::Asker;
use crate::identity::news::RECOVERY_KEY;
use crate::identity::service::{PeopleError, PeopleService, Shared};
use crate::not_wanted::{Item, Wish};
use ornis_access::{
    Assignment, ConfirmedAction, Invited, People, Person, ProductRole, Refused, Standing, Subject, user_name,
};
use ornis_one_time_link::{Link, Purpose};
use ornis_random::Randomness;
use ornis_record::{Action, Actor, Target, TargetMember};
use ornis_task::{Assistant, Assistants, Parameters};
use std::fmt::Write;
use std::sync::PoisonError;

/// An invitation that was just made. Its link is shown now and never again.
#[derive(Debug)]
pub struct Invitation {
    /// Who it is for.
    pub subject: Subject,
    /// The link.
    pub link: Link,
}

/// The assistants of the people, which the engine builds again after an interruption.
pub struct PeopleAssistants(pub Shared);

impl Assistants for PeopleAssistants {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        if identifier != PERSON_TASK {
            return None;
        }
        // The action and the target are those of the journal.
        PersonChange::of(parameters)?.assistant(&self.0, Action::RoleChanged, Target::new())
    }
}

/// A subject that nobody has: a random identifier of the form that the provider gives (RFC 9562, version 4).
fn draw_subject(randomness: &dyn Randomness) -> Result<Subject, PeopleError> {
    let mut bytes = [0_u8; 16];
    randomness.fill(&mut bytes).map_err(|_| PeopleError::Randomness)?;
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
    let mut text = String::with_capacity(36);
    for (position, byte) in bytes.iter().enumerate() {
        if matches!(position, 4 | 6 | 8 | 10) {
            text.push('-');
        }
        // Writing to a text never fails.
        let _written = write!(text, "{byte:02x}");
    }
    Subject::try_from(text).map_err(|_| PeopleError::Randomness)
}

impl PeopleService {
    /// Do `change` of `subject` as a task of `actor`, recorded as `action` on `target`.
    pub(super) fn change(
        &self,
        actor: Actor,
        subject: &Subject,
        (action, target): (Action, Target),
        change: impl FnOnce(&mut People) -> Result<(), Refused>,
    ) -> Result<(), PeopleError> {
        let mut people = self.people();
        let before = people.person(subject).cloned();
        change(&mut people)?;
        let after = people.person(subject).cloned().ok_or(Refused::Person)?;
        let change = PersonChange {
            subject: subject.clone(),
            before,
            after,
        };
        let assistant = change.assistant(&self.shared, action, target).ok_or(Refused::Name)?;
        self.engine
            .run(&PeopleAssistants(self.shared.clone()), &assistant, actor)?;
        Ok(())
    }

    /// A person of this name whom nobody knows yet: the provider answers before anything changes, and nobody else has its
    /// user name.
    pub(super) fn new_person(
        &self,
        name: &str,
        mail: Option<String>,
        role: Assignment,
    ) -> Result<Invited, PeopleError> {
        let accounts = self.shared.provider.accounts()?;
        let (used, subject) = (self.people(), draw_subject(self.randomness.as_ref())?);
        let is_used = |candidate: &str| {
            accounts.iter().any(|account| account.user_name == candidate)
                || used.present().any(|person| person.user_name == candidate)
        };
        Ok(Invited {
            subject,
            name: name.to_owned(),
            user_name: user_name(name, is_used),
            mail,
            role,
        })
    }

    /// Invite a person (ACS-6.2, ACS-6.6): its name and its role are all that is asked.
    pub fn invite(
        &self,
        asker: &Asker,
        name: &str,
        mail: Option<String>,
        role: Assignment,
    ) -> Result<Invitation, PeopleError> {
        let _turn = self.turn();
        self.require_administrator(asker.subject())?;
        let invited = self.new_person(name, mail, role)?;
        let subject = invited.subject.clone();
        let target = self.target(&subject).with(TargetMember::Role, role.key());
        let now = self.shared.clock.now();
        let change = |people: &mut People| people.invite(invited, now);
        self.change(
            self.actor(asker.subject()),
            &subject,
            (Action::PersonInvited, target),
            change,
        )?;
        let link = self.links().make(Purpose::Invitation, Some(subject.as_str()))?;
        Ok(Invitation { subject, link })
    }

    /// A new link for an invitation that nobody finished: the one before is void (ACS-6.2).
    pub fn invite_again(&self, asker: &Asker, subject: &Subject) -> Result<Invitation, PeopleError> {
        let _turn = self.turn();
        self.require_administrator(asker.subject())?;
        // Whoever opens the link has the role of the person: that of an administrator is not given with a session.
        if self.pending_invitation(subject)?.role.holds(ProductRole::Administrator) {
            asker.confirmed(ConfirmedAction::GiveRegistrationLink, subject)?;
        }
        self.close_registration(subject)?;
        let link = self.links().make(Purpose::Invitation, Some(subject.as_str()))?;
        let target = self.target_with_role(subject)?;
        self.record(self.actor(asker.subject()), Action::PersonInvited, target)?;
        Ok(Invitation {
            subject: subject.clone(),
            link,
        })
    }

    /// Cancel an invitation: its link is void and the person is gone.
    pub fn cancel_invitation(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.require_administrator(asker.subject())?;
        self.pending_invitation(subject)?;
        self.links().void(subject.as_str())?;
        let entry = (Action::LinkCancelled, self.target(subject));
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.remove(subject)
        })
    }

    fn pending_invitation(&self, subject: &Subject) -> Result<Person, PeopleError> {
        let person = self.person(subject)?;
        let is_pending = person.standing == Standing::Invited && !person.is_removed;
        is_pending.then_some(person).ok_or(Refused::Person.into())
    }

    /// A new registration link for a person who exists (ACS-6.5).
    pub fn registration_link(&self, asker: &Asker, subject: &Subject) -> Result<Link, PeopleError> {
        let _turn = self.turn();
        asker.confirmed(ConfirmedAction::GiveRegistrationLink, subject)?;
        self.require_administrator(asker.subject())?;
        let person = self.person(subject)?;
        if person.standing == Standing::Invited || person.is_deactivated || person.is_removed {
            return Err(Refused::Person.into());
        }
        self.close_registration(subject)?;
        self.record(
            self.actor(asker.subject()),
            Action::PersonRegistering,
            self.target(subject),
        )?;
        Ok(self.links().make(Purpose::Registration, Some(subject.as_str()))?)
    }

    /// Give `role` to `subject`. To name or to lower an administrator is confirmed.
    pub fn change_role(&self, asker: &Asker, subject: &Subject, role: Assignment) -> Result<(), PeopleError> {
        let _turn = self.turn();
        let old = self.person(subject)?.role;
        let is_administrator = |role: Assignment| role.holds(ProductRole::Administrator);
        match (is_administrator(old), is_administrator(role)) {
            (false, true) => asker.confirmed(ConfirmedAction::NameAdministrator, subject)?,
            (true, false) => asker.confirmed(ConfirmedAction::LowerAdministrator, subject)?,
            _ => {}
        }
        self.require_administrator(asker.subject())?;
        if is_administrator(old) && !is_administrator(role) {
            self.look_at_the_others(subject)?;
        }
        let target = self
            .target(subject)
            .with(TargetMember::Old, old.key())
            .with(TargetMember::New, role.key());
        let entry = (Action::RoleChanged, target);
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.change_role(subject, role).map(drop)
        })
    }

    /// Confirm that `subject`, who registered again, is an administrator again (ACS-6.5).
    pub fn confirm_administrator(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        asker.confirmed(ConfirmedAction::NameAdministrator, subject)?;
        self.require_administrator(asker.subject())?;
        let role = self.person(subject)?.role;
        let entry = (
            Action::PersonConfirmed,
            self.target(subject).with(TargetMember::Role, role.key()),
        );
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.confirm_administrator(subject, asker.subject())
        })
    }

    /// Whether a change of `person` that closes its door is one of an administrator, which is confirmed.
    fn allow_closing(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        if self.person(subject)?.role.holds(ProductRole::Administrator) {
            asker.confirmed(ConfirmedAction::RemoveAdministrator, subject)?;
            self.require_administrator(asker.subject())?;
            return self.look_at_the_others(subject);
        }
        self.require_administrator(asker.subject())
    }

    /// Deactivate `subject`.
    pub fn deactivate(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.allow_closing(asker, subject)?;
        let entry = (Action::PersonDeactivated, self.target_with_role(subject)?);
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.deactivate(subject)
        })?;
        Ok(self.links().void(subject.as_str())?)
    }

    /// Activate `subject` again. An administrator gets its role back with it, so it is confirmed.
    pub fn activate(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        if self.person(subject)?.role.holds(ProductRole::Administrator) {
            asker.confirmed(ConfirmedAction::ActivateAdministrator, subject)?;
        }
        self.require_administrator(asker.subject())?;
        let entry = (Action::PersonActivated, self.target_with_role(subject)?);
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.activate(subject)
        })
    }

    /// Remove `subject`. What names it stays (ACS-6.3).
    pub fn remove(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.allow_closing(asker, subject)?;
        let entry = (Action::PersonRemoved, self.target_with_role(subject)?);
        self.remember_address(subject);
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.remove(subject)
        })?;
        Ok(self.links().void(subject.as_str())?)
    }

    /// The administrators were looked at, and `asker` keeps them (ACS-3.8).
    pub fn review_administrators(&self, asker: &Asker) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.require_administrator(asker.subject())?;
        self.record(
            self.actor(asker.subject()),
            Action::AdministratorsReviewed,
            Target::new(),
        )?;
        let now = self.shared.clock.now();
        Ok(self.shared.file.change(|people| people.review(now))?)
    }

    /// A second administrator is not wanted (ACS-3.3), or it is again (ADM-1.12).
    pub fn wish_for_administrators(&self, asker: &Asker, wish: Wish) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.require_administrator(asker.subject())?;
        let target = wish.target(Item::SecondAdministrator);
        self.record(self.actor(asker.subject()), Action::ChoiceNotWanted, target)?;
        Ok(self.shared.file.change(match wish {
            Wish::NotWanted => People::want_one_administrator,
            Wish::Undone => People::want_second_administrator,
        })?)
    }

    /// `asker` does not want a second passkey for itself, or wants it again: the record alone keeps it (ADM-1.12).
    pub fn wish_for_passkeys(&self, asker: &Asker, wish: Wish) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.person(asker.subject())?;
        let target = wish.target(Item::SecondPasskey);
        self.record(self.actor(asker.subject()), Action::ChoiceNotWanted, target)
    }

    /// Whether `subject` does not want a second passkey. When the record cannot be read, nobody said it.
    pub fn is_content_with_one_passkey(&self, subject: &Subject) -> bool {
        let mut content = self
            .without_second_passkey
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let _read = content.follow(&record);
        content.has(self.people().issuer(), subject.as_str())
    }

    /// The notice of a passkey that was not made from Ornis was read, and `asker` found out whose it was (IDP-4.11).
    pub fn review_passkey(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.require_administrator(asker.subject())?;
        self.person(subject)?;
        self.record(
            self.actor(asker.subject()),
            Action::PasskeyReviewed,
            self.target(subject),
        )
    }

    /// The notice of another recovery key was read, and `asker` knows who changed it (BKP-2.11).
    pub fn review_recovery_key(&self, asker: &Asker) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.require_administrator(asker.subject())?;
        let target = Target::new().with(TargetMember::Item, RECOVERY_KEY);
        self.record(self.actor(asker.subject()), Action::KeyReviewed, target)
    }

    /// Ask the provider for the passkeys of every active administrator but `subject`, before one is taken away: a person
    /// may have removed its own (ACS-3.1).
    fn look_at_the_others(&self, subject: &Subject) -> Result<(), PeopleError> {
        let people = self.people();
        let others = people.present().filter(|person| person.subject != *subject);
        for other in others.filter(|person| person.is_active_administrator(people.issuer())) {
            self.look_at(&other.subject)?;
        }
        Ok(())
    }

    /// Remove the lost passkey `passkey` of `subject` and end its sessions (ACS-6.4). That of an administrator is
    /// confirmed.
    pub fn remove_passkey(&self, asker: &Asker, subject: &Subject, passkey: &str) -> Result<(), PeopleError> {
        let _turn = self.turn();
        let is_of_administrator = self.person(subject)?.role.holds(ProductRole::Administrator);
        if is_of_administrator {
            asker.confirmed(ConfirmedAction::RemovePasskey, subject)?;
        }
        self.require_administrator(asker.subject())?;
        if is_of_administrator {
            self.look_at_the_others(subject)?;
        }
        let entry = (
            Action::PasskeyRemoved,
            self.target_with_role(subject)?.with(TargetMember::Item, passkey),
        );
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.remove_passkey(subject, passkey)
        })
    }

    /// Bring the provider to what the record says of `subject`: an administrator confirmed that a
    /// difference is corrected (ACS-1.10).
    pub fn correct(&self, asker: &Asker, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        asker.confirmed(ConfirmedAction::NameAdministrator, subject)?;
        self.require_administrator(asker.subject())?;
        let role = self.person(subject)?.role;
        let entry = (
            Action::RoleChanged,
            self.target(subject).with(TargetMember::New, role.key()),
        );
        self.change(self.actor(asker.subject()), subject, entry, |people| {
            people.tell_again(subject)
        })
    }
}

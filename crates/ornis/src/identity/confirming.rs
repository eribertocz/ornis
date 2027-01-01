//! The confirmation of an action by a fresh sign-in (ACS-3.5), for one action on one person, once.

use crate::identity::service::{PeopleError, PeopleService};
use ornis_access::{ConfirmationRequired, ConfirmedAction, FreshSignIn, Provider, Subject, confirms};
use ornis_record::Actor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

/// An action that its administrator confirmed with a fresh sign-in (ACS-3.5). Only
/// [`PeopleService::confirm`] makes one, for one action on one person, and it is good for one use: whoever has only
/// the session of the administrator does nothing else with it.
#[derive(Debug)]
pub struct Confirmed {
    action: ConfirmedAction,
    on: Option<Subject>,
    by: Subject,
    was_used: AtomicBool,
}

impl Confirmed {
    /// Who confirmed it.
    pub const fn by(&self) -> &Subject {
        &self.by
    }

    /// Use it for `action` on the person `on`; an action on nobody has none.
    pub fn spend(&self, action: ConfirmedAction, on: Option<&Subject>) -> Result<(), ConfirmationRequired> {
        let is_this = self.action == action && self.on.as_ref() == on;
        let is_new = is_this && !self.was_used.swap(true, Ordering::AcqRel);
        is_new.then_some(()).ok_or(ConfirmationRequired)
    }
}

/// Who does an action on nobody, such as a rotation: its confirmation is already spent on it.
#[derive(Debug)]
pub struct Authorized {
    action: ConfirmedAction,
    actor: Actor,
}

impl Authorized {
    /// `action` by the person (`issuer`, `subject`) of a company, whose fresh sign-in the console has just looked at.
    pub(crate) fn of_company(action: ConfirmedAction, (issuer, subject): (&str, &str)) -> Self {
        let actor = Actor::Person {
            issuer: issuer.to_owned(),
            subject: subject.to_owned(),
        };
        Self { action, actor }
    }

    /// Who does it, when it is `action`.
    pub fn actor_of(self, action: ConfirmedAction) -> Result<Actor, ConfirmationRequired> {
        (self.action == action)
            .then_some(self.actor)
            .ok_or(ConfirmationRequired)
    }
}

/// Who asks for a change: an administrator, with a confirmation for what needs one.
#[derive(Debug)]
pub enum Asker {
    /// It is signed in.
    SignedIn(Subject),
    /// It confirmed this very action.
    Confirmed(Confirmed),
}

impl Asker {
    pub(super) const fn subject(&self) -> &Subject {
        match self {
            Self::SignedIn(subject) => subject,
            Self::Confirmed(confirmed) => &confirmed.by,
        }
    }

    /// Refuse it without a confirmation of `action` on `subject`.
    pub(super) fn confirmed(&self, action: ConfirmedAction, subject: &Subject) -> Result<(), ConfirmationRequired> {
        match self {
            Self::SignedIn(_) => Err(ConfirmationRequired),
            Self::Confirmed(confirmed) => confirmed.spend(action, Some(subject)),
        }
    }
}

impl PeopleService {
    /// Spend `confirmed` on `action`, which is on nobody.
    pub fn authorize(
        &self,
        confirmed: &Confirmed,
        action: ConfirmedAction,
    ) -> Result<Authorized, ConfirmationRequired> {
        confirmed.spend(action, None)?;
        let actor = self.actor(confirmed.by());
        Ok(Authorized { action, actor })
    }

    /// Take `sign_in` as the confirmation of `action` on the person `on`, which `person` asked for at `asked`. Its passkeys are
    /// looked at first: with one that `ornis` does not know it confirms nothing, and that one is removed.
    pub fn confirm(
        &self,
        (action, on): (ConfirmedAction, Option<&Subject>),
        person: &Subject,
        sign_in: &FreshSignIn,
        asked: SystemTime,
    ) -> Result<Confirmed, PeopleError> {
        let _turn = self.turn();
        let unknown = self.look_at(person)?.unknown > 0;
        let people = self.people();
        let owes = people.person(person).is_none_or(|person| person.pending.is_some());
        let identity = (people.issuer(), person.as_str());
        let now = self.shared.clock.now();
        confirms(Provider::Bundled, sign_in, identity, asked, now, unknown || owes)?;
        if action == ConfirmedAction::AddPasskey {
            // Whoever it is, and only for itself (IDP-4.11).
            let is_in = self.person(person)?.group().is_some();
            (on == Some(person) && is_in)
                .then_some(())
                .ok_or(ConfirmationRequired)?;
        } else {
            self.require_administrator(person)?;
        }
        Ok(Confirmed {
            action,
            on: on.cloned(),
            by: person.clone(),
            was_used: AtomicBool::new(false),
        })
    }
}

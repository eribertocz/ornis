//! "People and roles" (ACS-6.1): what an administrator sees of the people, and what it changes. Every rule is of the people
//! themselves; here each order reaches them as its person gave it.

use super::behind::Behind;
use super::entering::asker_of;
use super::moment::{clock, moment};
use super::operations::body;
use crate::identity::{Asker, PeopleError, PeopleService};
use ornis_access::{
    Asked, Assignment, ConfirmedAction, KnownPasskey, People, Person, ProductRole, Refused, Standing, Subject,
};
use ornis_catalog::ErrorKey;
use ornis_clock::Zone;
use ornis_console::{Call, Fresh, Given, Refusal};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// `RoleChange` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleChange {
    role: String,
    auditor: bool,
}

impl RoleChange {
    fn assignment(&self) -> Result<Assignment, Refusal> {
        let role = ProductRole::of_key(&self.role).map_err(|_| Refusal::malformed())?;
        // An auditor alone is not one of its choices.
        (role != ProductRole::Auditor)
            .then(|| Assignment::new(role, self.auditor))
            .ok_or(Refusal::malformed())
    }
}

/// The role of `role` and whether it audits too, as the document writes them.
pub(super) fn role_of(role: Assignment) -> (&'static str, bool) {
    let roles = role.roles();
    (roles.first().map_or("auditor", |role| role.key()), roles.len() > 1)
}

/// `Passkey` of the document: of its device and of its last use no provider says anything to `ornis`.
pub(super) fn written_passkey(passkey: &KnownPasskey) -> Value {
    json!({ "passkey": passkey.identifier, "device": null, "name": null, "last_used": null })
}

fn state_of(person: &Person) -> &'static str {
    match person.standing {
        _ if person.is_deactivated => "deactivated",
        Standing::Registering | Standing::Invited => "registering",
        Standing::Active if person.waits => "waits",
        Standing::Active => "active",
    }
}

/// `Person` of the document, for who signed in as `you`.
fn written_person(person: &Person, you: &str) -> Value {
    let (role, auditor) = role_of(person.role);
    json!({
        "person": person.subject.as_str(),
        "name": person.name,
        "role": role,
        "auditor": auditor,
        "you": person.subject.as_str() == you,
        "state": state_of(person),
        "passkeys": person.passkeys.iter().map(written_passkey).collect::<Vec<_>>(),
    })
}

/// `PendingInvitation` of the document. The last link says when it ends; without any, a restore voided it (IDP-8.8).
fn written_invitation(person: &Person, people: &PeopleService, zone: &Zone) -> Value {
    let (role, auditor) = role_of(person.role);
    let link = people.last_link(&person.subject);
    json!({
        "person": person.subject.as_str(),
        "name": person.name,
        "role": role,
        "auditor": auditor,
        "expires": moment(link.as_ref().map_or(person.added, |link| link.expires), zone),
        "expired": !link.is_some_and(|link| link.is_alive()),
    })
}

impl Behind {
    /// The people of the bundled provider; those of a company are changed there (ACS-5).
    pub(super) fn own_people(&self) -> Result<&Arc<PeopleService>, Refusal> {
        self.entrance.people().ok_or(Refusal::absent())
    }

    /// The person that the address of `call` names.
    pub(super) fn person_of(&self, call: &Call) -> Result<Person, Refusal> {
        let subject = Subject::try_from(call.value("person").to_owned()).map_err(|_| Refusal::absent())?;
        let people = self.own_people()?.people();
        let person = people.person(&subject).filter(|person| !person.is_removed);
        person.cloned().ok_or(Refusal::absent())
    }

    /// Who asks for `call`: with the fresh sign-in, who confirmed `action` on `subject` and nothing else.
    pub(super) fn asker(
        &self,
        call: &Call,
        fresh: Option<&Fresh>,
        (action, subject): (Option<ConfirmedAction>, &Subject),
    ) -> Result<Asker, Refusal> {
        let (Some(fresh), Some(action)) = (fresh, action) else {
            return asker_of(&call.person);
        };
        let who = Subject::try_from(call.person.subject.clone()).map_err(|_| Refusal::not_allowed())?;
        let confirmed = self
            .own_people()?
            .confirm((action, Some(subject)), &who, &fresh.sign_in, fresh.asked);
        confirmed.map(Asker::Confirmed).map_err(|error| self.refusal_of(&error))
    }

    /// Why a change of `person` was refused, with the words of its text.
    pub(super) fn refused(&self, error: &PeopleError, person: &Person) -> Refusal {
        let refusal = self.refusal_of(error);
        if *error == PeopleError::Refused(Refused::LastAdministrator) {
            let text = ErrorKey::LAST_ADMINISTRATOR.identifier();
            return refusal.with_text(text).with("name", person.name.clone());
        }
        refusal
    }

    /// The same before anybody signs in again for it: what the rules refuse now.
    fn would(&self, person: &Person, change: impl FnOnce(&mut People) -> Result<(), Refused>) -> Result<(), Refusal> {
        let mut people = self.own_people()?.people();
        change(&mut people).map_err(|error| self.refused(&error.into(), person))
    }
}

const fn holds(action: ConfirmedAction) -> impl Fn(&Person) -> Option<ConfirmedAction> {
    move |person: &Person| match person.role {
        Assignment::Administrator | Assignment::AdministratorAuditor => Some(action),
        _ => None,
    }
}

/// What the change of `person` to `role` is, when it is confirmed: to name or to lower an administrator.
fn of_role(person: &Person, role: Assignment) -> Option<ConfirmedAction> {
    let is_administrator = |role: Assignment| role.holds(ProductRole::Administrator);
    match (is_administrator(person.role), is_administrator(role)) {
        (false, true) => Some(ConfirmedAction::NameAdministrator),
        (true, false) => Some(ConfirmedAction::LowerAdministrator),
        _ => None,
    }
}

/// The words of `Confirmed` for a change of `person`.
fn done(person: &Person) -> Given {
    Given {
        parameters: BTreeMap::from([("name".to_owned(), person.name.clone())]),
        ..Given::default()
    }
}

/// `getPeople`.
pub(super) fn read(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let people = behind.own_people()?;
    let all = people.people();
    let (invited, others): (Vec<&Person>, Vec<&Person>) =
        all.present().partition(|person| person.standing == Standing::Invited);
    let (others, invited) = (others.into_iter(), invited.into_iter());
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "people": others.map(|person| written_person(person, &call.person.subject)).collect::<Vec<_>>(),
        "invitations": invited.map(|person| written_invitation(person, people, &zone)).collect::<Vec<_>>(),
        // No mail of this version has a link in it.
        "mail": false,
        "devices": behind.devices()?,
        "review": all.asked(now).contains(&Asked::Review),
    })))
}

/// `reviewAdministrators`.
pub(super) fn review(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let reviewed = behind.own_people()?.review_administrators(&asker_of(&call.person)?);
    reviewed.map_err(|error| behind.refusal_of(&error))?;
    Ok(Given::default())
}

/// `changeRole`.
pub(super) fn change_role(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let (person, role) = (behind.person_of(call)?, body::<RoleChange>(call)?.assignment()?);
    let asker = behind.asker(call, fresh, (of_role(&person, role), &person.subject))?;
    let changed = behind.own_people()?.change_role(&asker, &person.subject, role);
    changed.map_err(|error| behind.refused(&error, &person))?;
    let mut given = done(&person);
    given.parameters.insert("role".to_owned(), role_of(role).0.to_owned());
    Ok(given)
}

/// Whether `changeRole` is confirmed.
pub(super) fn confirms_role(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let (person, role) = (behind.person_of(call)?, body::<RoleChange>(call)?.assignment()?);
    behind.would(&person, |people| people.change_role(&person.subject, role).map(drop))?;
    Ok(of_role(&person, role).is_some())
}

/// Something that is done to the person that the address names.
type Act = fn(&PeopleService, &Asker, &Subject) -> Result<(), PeopleError>;

fn change(
    behind: &Behind,
    (call, fresh): (&Call, Option<&Fresh>),
    action: impl Fn(&Person) -> Option<ConfirmedAction>,
    act: Act,
) -> Result<Given, Refusal> {
    let person = behind.person_of(call)?;
    let asker = behind.asker(call, fresh, (action(&person), &person.subject))?;
    act(behind.own_people()?, &asker, &person.subject).map_err(|error| behind.refused(&error, &person))?;
    Ok(done(&person))
}

/// `confirmAdministrator`.
pub(super) fn confirm(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let action = |_: &Person| Some(ConfirmedAction::NameAdministrator);
    change(behind, (call, fresh), action, PeopleService::confirm_administrator)
}

/// Whether `confirmAdministrator` is confirmed: always, for who waits for it.
pub(super) fn confirms_confirmation(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    behind.person_of(call)?.waits.then_some(true).ok_or(Refusal::absent())
}

/// `deactivatePerson`.
pub(super) fn deactivate(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let action = holds(ConfirmedAction::RemoveAdministrator);
    change(behind, (call, fresh), action, PeopleService::deactivate)
}

/// `activatePerson`.
pub(super) fn activate(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let action = holds(ConfirmedAction::ActivateAdministrator);
    change(behind, (call, fresh), action, PeopleService::activate)
}

/// `removePerson`.
pub(super) fn remove(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let action = holds(ConfirmedAction::RemoveAdministrator);
    change(behind, (call, fresh), action, PeopleService::remove)
}

/// `removePasskey`.
pub(super) fn remove_passkey(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let person = behind.person_of(call)?;
    let action = holds(ConfirmedAction::RemovePasskey)(&person);
    let asker = behind.asker(call, fresh, (action, &person.subject))?;
    let removed = behind
        .own_people()?
        .remove_passkey(&asker, &person.subject, call.value("passkey"));
    removed.map_err(|error| behind.refused(&error, &person))?;
    Ok(done(&person))
}

/// Whether an order on the person of `call` is confirmed: when that one is an administrator.
pub(super) fn is_of_administrator(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let person = behind.person_of(call)?;
    match call.operation.as_str() {
        "deactivatePerson" => behind.would(&person, |people| people.deactivate(&person.subject))?,
        "removePerson" => behind.would(&person, |people| people.remove(&person.subject))?,
        "removePasskey" => {
            let passkey = call.value("passkey");
            behind.would(&person, |people| people.remove_passkey(&person.subject, passkey))?;
        }
        _ => {}
    }
    Ok(person.role.holds(ProductRole::Administrator))
}

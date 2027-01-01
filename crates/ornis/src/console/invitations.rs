//! The one-time links that an administrator gives (ACS-6.2, ACS-6.5): each is in one answer, and nowhere else.

use super::behind::Behind;
use super::drawn::code;
use super::entering::asker_of;
use super::mailing::Says;
use super::moment::{clock, moment};
use super::operations::body;
use super::people::role_of;
use crate::identity::PeopleError;
use ornis_access::{Assignment, ConfirmedAction, Person, ProductRole, Standing, Subject};
use ornis_configuration::Devices;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_one_time_link::{Link, Phase};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::SystemTime;

/// `NewPerson` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewPerson {
    name: String,
    mail: Option<String>,
    role: String,
    auditor: bool,
}

/// `Invitation` of the document, with the `link` of `kind` that `call` asked for `person`. It goes to the mail address of that person
/// too, when it has one and it can be sent.
fn written(
    (behind, call): (&Behind, &Call),
    person: &Person,
    (kind, link, guide): (&str, &Link, Option<Value>),
) -> Result<Value, Refusal> {
    let zone = behind.doors.zone.zone();
    let (role, _) = role_of(person.role);
    let address = link.address(&behind.facts.console);
    let kept = behind
        .own_people()?
        .last_link(&person.subject)
        .ok_or(Refusal::failed())?;
    // Before the mail, which nobody takes back.
    let code = code(&address)?;
    let says = Says {
        kind,
        actor: &call.person.name,
        until: &zone.written(kept.expires),
        link: &address,
        guide: guide.as_ref(),
    };
    let mail = behind.mail_link(person, &call.person.issuer, &says);
    Ok(json!({
        "person": person.subject.as_str(),
        "name": person.name,
        "role": role,
        "kind": kind,
        "link": address.as_str(),
        "code": code,
        "expires": moment(kept.expires, &zone),
        "mail": mail,
        "guide": guide,
    }))
}

/// What is given once: the answer `body`, with a link in it.
fn once(body: Value) -> Given {
    Given {
        once: Some("link"),
        ..Given::read(body)
    }
}

/// `invitePerson`.
pub(super) fn invite(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let new: NewPerson = body(call)?;
    let role = ProductRole::of_key(&new.role).map_err(|_| Refusal::malformed())?;
    // An administrator is named once it signed in (ACS-2.2), and no address is asked while no mail leaves.
    let has_way = behind.mail.is_some() || new.mail.is_none();
    if !matches!(role, ProductRole::Reader | ProductRole::Author) || !has_way {
        return Err(Refusal::malformed());
    }
    if behind.configuration()?.installation.devices == Devices::ThisComputer {
        // Nobody could open the link (ACS-6.2).
        return Err(Refusal::absent());
    }
    let people = behind.own_people()?;
    let role = Assignment::new(role, new.auditor);
    // Before the link, which nobody reads again: what fails here changes nothing.
    let guide = behind.guide()?;
    let invited = people.invite(&asker_of(&call.person)?, new.name.trim(), new.mail, role);
    let invited = invited.map_err(|error| match &error {
        PeopleError::Refused(refused) if refused.code().is_none() => Refusal::malformed(),
        error => behind.refusal_of(error),
    })?;
    let person = people.people().person(&invited.subject).cloned();
    let person = person.ok_or(Refusal::failed())?;
    Ok(once(written(
        (behind, call),
        &person,
        ("invitation", &invited.link, guide),
    )?))
}

/// `inviteAgain`.
pub(super) fn again(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let person = behind.person_of(call)?;
    let is_administrator = person.role.holds(ProductRole::Administrator);
    let action = is_administrator.then_some(ConfirmedAction::GiveRegistrationLink);
    let asker = behind.asker(call, fresh, (action, &person.subject))?;
    let guide = behind.guide()?;
    let invited = behind.own_people()?.invite_again(&asker, &person.subject);
    let invited = invited.map_err(|error| behind.refused(&error, &person))?;
    Ok(once(written(
        (behind, call),
        &person,
        ("invitation", &invited.link, guide),
    )?))
}

/// Whether `inviteAgain` is confirmed; what nobody can invite again is not.
pub(super) fn confirms_again(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let person = behind.person_of(call)?;
    let is_invited = person.standing == Standing::Invited;
    is_invited.then_some(()).ok_or(Refusal::absent())?;
    Ok(person.role.holds(ProductRole::Administrator))
}

/// `cancelInvitation`.
pub(super) fn cancel(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let person = behind.person_of(call)?;
    let cancelled = behind
        .own_people()?
        .cancel_invitation(&asker_of(&call.person)?, &person.subject);
    cancelled.map_err(|error| behind.refused(&error, &person))?;
    Ok(Given::default())
}

/// `giveRegistrationLink`.
pub(super) fn register_again(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let person = behind.person_of(call)?;
    let action = Some(ConfirmedAction::GiveRegistrationLink);
    let asker = behind.asker(call, fresh, (action, &person.subject))?;
    let guide = behind.guide()?;
    let link = behind.own_people()?.registration_link(&asker, &person.subject);
    let link = link.map_err(|error| behind.refused(&error, &person))?;
    Ok(once(written((behind, call), &person, ("registration", &link, guide))?))
}

/// Whether `giveRegistrationLink` is confirmed: always, for who can have one.
pub(super) fn confirms_registration(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let person = behind.person_of(call)?;
    let has_one = person.standing != Standing::Invited && !person.is_deactivated;
    has_one.then_some(true).ok_or(Refusal::absent())
}

/// What became of the last link of `subject`.
fn state_of(behind: &Behind, subject: &Subject, now: SystemTime) -> Result<&'static str, Refusal> {
    let people = behind.own_people()?;
    Ok(match people.last_link(subject).map(|link| (link.phase, link.expires)) {
        Some((Phase::Open | Phase::Used { .. }, expires)) if now < expires => "waiting",
        Some((Phase::Done, _)) => "entered",
        _ => "expired",
    })
}

/// `getLinkState`.
pub(super) fn state(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    // Who cancelled it, or removed its person, ended it too.
    let subject = Subject::try_from(call.value("person").to_owned()).map_err(|_| Refusal::absent())?;
    behind
        .own_people()?
        .people()
        .person(&subject)
        .ok_or(Refusal::absent())?;
    Ok(Given::read(
        json!({ "clock": clock(now, &zone), "state": state_of(behind, &subject, now)? }),
    ))
}

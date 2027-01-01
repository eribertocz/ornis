//! The passkeys of the person of the session, whatever its role (ADM-5.1, IDP-4.11).

use super::behind::Behind;
use super::moment::clock;
use super::people::written_passkey;
use ornis_access::{ConfirmedAction, Person, Subject};
use ornis_console::{Call, Fresh, Given, Refusal};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::SystemTime;

/// Whether `person` may make another passkey now, in the page that was opened for it.
fn is_registering(person: &Person, now: SystemTime) -> bool {
    let open = |admission: &ornis_access::Admission| admission.passkey.is_none() && now < admission.until;
    person.admission.as_ref().is_some_and(open)
}

fn own(behind: &Behind, call: &Call) -> Option<Person> {
    let subject = Subject::try_from(call.person.subject.clone()).ok()?;
    behind.entrance.people()?.people().person(&subject).cloned()
}

/// `getOwnPasskeys`. While the page of the provider is open the provider is asked, so that the new one is seen at once.
pub(super) fn read(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let mut person = own(behind, call);
    if let (Some(people), Some(known)) = (behind.entrance.people(), &person)
        && is_registering(known, now)
    {
        // Without an answer what was known is shown, and the page asks again.
        let _looked = people.admit(&known.subject);
        person = own(behind, call);
    }
    let passkeys = person.iter().flat_map(|person| &person.passkeys).map(written_passkey);
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "passkeys": passkeys.collect::<Vec<_>>(),
        "registering": person.as_ref().is_some_and(|person| is_registering(person, now)),
    })))
}

/// `openOwnPasskey`, after the fresh sign-in: the page of the provider where that person, and no other, makes one.
pub(super) fn open(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let (fresh, people) = (fresh.ok_or(Refusal::unconfirmed())?, behind.own_people()?);
    let who = Subject::try_from(call.person.subject.clone()).map_err(|_| Refusal::not_allowed())?;
    let action = (ConfirmedAction::AddPasskey, Some(&who));
    let confirmed = people.confirm(action, &who, &fresh.sign_in, fresh.asked);
    let confirmed = confirmed.map_err(|error| behind.refusal_of(&error))?;
    let page = people.second_passkey(&confirmed);
    Ok(Given::read(Value::String(
        page.map_err(|error| behind.refusal_of(&error))?,
    )))
}

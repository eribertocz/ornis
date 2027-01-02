//! What a restore waits for a person to say, with the services held (BKP-5.6): only the session that gave its order says it. Nobody
//! can be asked for a role then, so no other one is answered, whoever it is.

use super::behind::{Shown, Surroundings, Told};
use super::moment::clock;
use super::operations::body;
use super::people::role_of;
use super::restoring::KINDS;
use super::tasks::Tasks;
use crate::identity::ProviderPage;
use crate::restore::{Desk, WaitsFor};
use ornis_access::{People, Person, Standing, Subject};
use ornis_console::{Call, Given, Refusal, SessionKey};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{MutexGuard, PoisonError};
use std::time::Duration;

/// How long the page of the provider works (IDP-8.5).
const PAGE: Duration = Duration::from_secs(5 * 60);

/// The operations of the session that drives a restore.
const OWN: [&str; 5] = [
    "getRestore",
    "confirmRestoredPeople",
    "nameRestoredAdministrator",
    "createRestoredAdministrator",
    "openRestoredAdministrator",
];

/// Who drives the restore that goes on, and the page of the provider for the administrator that it created.
#[derive(Default)]
pub(super) struct Driver {
    pub session: Option<SessionKey>,
    page: Option<(Duration, ProviderPage)>,
}

/// `RestoredPeople` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoredPeople {
    deactivated: Vec<String>,
}

/// `RestoredAdministrator` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoredAdministrator {
    person: String,
}

/// `NewAdministrator` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewAdministrator {
    name: String,
}

impl Shown {
    pub(super) fn driving(&self) -> MutexGuard<'_, Driver> {
        self.driver.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `session` drives the restore that goes on, and `operation` is one of its own.
    pub(super) fn is_answer(&self, operation: &str, session: SessionKey) -> bool {
        OWN.contains(&operation) && self.driving().session == Some(session)
    }
}

/// What a restore is, for the one session that drives it or for everybody while none goes on.
pub(super) struct Restoring<'program> {
    pub doors: &'program Surroundings,
    pub facts: &'program Told,
    pub tasks: &'program Tasks,
    pub desk: &'program Desk,
    pub shown: &'program Shown,
    /// The clock of the waits, as it is now.
    pub elapsed: Duration,
}

/// `RestoreQuestion` of the document.
fn written_question(asked: &WaitsFor, is_registering: bool) -> Value {
    let person = |person: &Person| {
        let (role, auditor) = role_of(person.role);
        json!({ "person": person.subject.as_str(), "name": person.name, "role": role, "auditor": auditor })
    };
    let (about, people): (&str, Vec<Value>) = match asked {
        WaitsFor::People(people) => ("people", people.present().filter(signs_in).map(person).collect()),
        WaitsFor::Administrator(people) => ("administrator", candidates(people).into_iter().map(person).collect()),
    };
    json!({ "about": about, "people": people, "registering": is_registering })
}

/// Whether `person` may sign in, by the backup.
fn signs_in(person: &&Person) -> bool {
    !person.is_deactivated && person.standing != Standing::Invited
}

/// Who may be named an administrator: who can sign in.
fn candidates(people: &People) -> Vec<&Person> {
    let can = |person: &&Person| people.clone().name_after_restore(&person.subject);
    people.present().filter(can).collect()
}

fn subject(text: String) -> Result<Subject, Refusal> {
    Subject::try_from(text).map_err(|_| Refusal::malformed())
}

impl Restoring<'_> {
    /// `getRestore`, with what undoes the last one and how it ended, which nobody knows while one goes on.
    pub fn read(&self, call: &Call, (undo, outcome): (Option<Value>, Option<Value>)) -> Given {
        let (zone, now) = (self.doors.zone.zone(), self.doors.clock.now());
        let restores = self.desk.restores();
        let asked = restores.as_ref().and_then(|restores| restores.waits_for());
        let is_registering = restores.as_ref().is_some_and(|restores| restores.is_registering());
        let checked = self.shown.checked.of(call.session, self.elapsed);
        Given::read(json!({
            "clock": clock(now, &zone),
            "task": self.tasks.running_of(&KINDS),
            "checked": checked.map(|checked| checked.written(&zone, &self.facts.dashboards)),
            "unreadable": restores.and_then(|restores| restores.unreadable()),
            "undo": undo,
            "question": asked.map(|asked| written_question(&asked, is_registering)),
            "outcome": outcome,
        }))
    }

    /// Do one of the operations of the session that drives the restore.
    pub fn answer(&self, call: &Call) -> Result<Given, Refusal> {
        match call.operation.as_str() {
            "getRestore" => Ok(self.read(call, (None, None))),
            "confirmRestoredPeople" => self.confirm_people(call),
            "nameRestoredAdministrator" => self.name_administrator(call),
            "createRestoredAdministrator" => self.create_administrator(call),
            "openRestoredAdministrator" => Ok(Given::read(Value::String(self.take_page()))),
            _ => Err(Refusal::failed()),
        }
    }

    fn confirm_people(&self, call: &Call) -> Result<Given, Refusal> {
        let people: RestoredPeople = body(call)?;
        let taken_off: Result<Vec<Subject>, Refusal> = people.deactivated.into_iter().map(subject).collect();
        let taken_off = taken_off?;
        let restores = self.desk.restores().ok_or(Refusal::absent())?;
        restores.answer_people(taken_off).ok_or(Refusal::absent())?;
        Ok(Given::default())
    }

    fn name_administrator(&self, call: &Call) -> Result<Given, Refusal> {
        let named = subject(body::<RestoredAdministrator>(call)?.person)?;
        let restores = self.desk.restores().ok_or(Refusal::absent())?;
        restores.answer_administrator(&named).ok_or(Refusal::absent())?;
        Ok(Given::default())
    }

    fn create_administrator(&self, call: &Call) -> Result<Given, Refusal> {
        let new: NewAdministrator = body(call)?;
        let restores = self.desk.restores().ok_or(Refusal::absent())?;
        let created = restores
            .create_administrator(new.name.trim())
            .ok_or(Refusal::absent())?;
        let page = created.map_err(|error| super::entering::refusal_of(&error, Refusal::failed))?;
        self.shown.driving().page = Some((self.elapsed, page));
        Ok(Given::default())
    }

    /// The page of the provider, once; the first screen when there is none or its code ended.
    fn take_page(&self) -> String {
        let page = self.shown.driving().page.take();
        let page = page.filter(|(made, _)| self.elapsed.saturating_sub(*made) < PAGE);
        page.map_or_else(|| "/".to_owned(), |(_, page)| page.expose().to_owned())
    }
}

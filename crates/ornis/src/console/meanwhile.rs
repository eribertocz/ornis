//! The console while the program does a task that nothing may follow, such as a restore or an opening (ARC-3.3): its page goes on
//! with the progress, and nothing else is done.

use super::behind::{Behind, Shown, Surroundings, Told};
use super::driving::Restoring;
use super::tasks::Tasks;
use crate::restore::{Desk, WaitsFor};
use ornis_clock::Monotonic;
use ornis_console::{Call, Given, Person, Refusal, SessionKey};
use ornis_durable::Log;
use ornis_record::Actor;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What stays of the program: nothing of it reads what the task writes, but its journal and the record.
pub struct Meanwhile {
    pub(super) doors: Surroundings,
    pub(super) facts: Told,
    pub(super) log: Arc<dyn Log>,
    tasks: Tasks,
    /// Where the restore that goes on asks, what was shown, and the clock of the waits.
    restores: Desk,
    shown: Arc<Shown>,
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// The names of the persons as they were, by their issuer and subject.
    names: BTreeMap<(String, String), String>,
}

impl Meanwhile {
    /// That of `behind`, which ends.
    pub(super) fn of(behind: &Behind) -> Self {
        let people = behind.entrance.people().map(|service| service.people());
        let names = people.iter().flat_map(|people| {
            let issuer = people.issuer().to_owned();
            let person = move |person: &ornis_access::Person| {
                ((issuer.clone(), person.subject.to_string()), person.name.clone())
            };
            people.everybody().map(person)
        });
        Self {
            doors: behind.doors.clone(),
            facts: behind.facts.clone(),
            log: behind.engine.log.clone(),
            tasks: behind.tasks.clone(),
            restores: behind.assistance.restores.clone(),
            shown: behind.shown.clone(),
            monotonic: behind.monotonic.clone(),
            names: names.collect(),
        }
    }

    /// The task that nothing may follow holds the lock (ADM-7.1).
    pub(super) fn busy(&self) -> Refusal {
        Refusal::busy(self.tasks.busy(&self.doors.zone.zone(), None))
    }

    /// Whether `operation` is of `session`, which drives the restore that goes on (BKP-5.6).
    pub(super) fn is_answer(&self, operation: &str, session: SessionKey) -> bool {
        self.shown.is_answer(operation, session)
    }

    /// Do `call` when it is so. Any other order was refused before, and nothing else can be read until the task ends.
    pub(super) fn answer(&self, call: &Call) -> Result<Given, Refusal> {
        if !self.is_answer(&call.operation, call.session) {
            return Err(Refusal::failed());
        }
        let restoring = Restoring {
            doors: &self.doors,
            facts: &self.facts,
            tasks: &self.tasks,
            desk: &self.restores,
            shown: &self.shown,
            elapsed: self.monotonic.elapsed(),
        };
        restoring.answer(call)
    }

    /// `Task` of the document for `person`. What it asks is only for the `session` that drives it: any other one reads the progress
    /// (BKP-5.6).
    pub(super) fn state_of(&self, task: &str, (person, session): (&Person, SessionKey)) -> Option<Value> {
        let named = |actor: &Actor| {
            let Actor::Person { issuer, subject } = actor else {
                return Value::Null;
            };
            let is_you = (issuer, subject) == (&person.issuer, &person.subject);
            let known = self.names.get(&(issuer.clone(), subject.clone()));
            let known = if is_you { Some(&person.name) } else { known };
            json!({ "name": known.unwrap_or(subject), "you": is_you })
        };
        let mut state = self.tasks.state(task, &self.doors.zone.zone(), &named)?;
        let asked = self.restores.restores().and_then(|restores| restores.waits_for());
        // Only the task that goes on waits.
        let is_asked = state["state"] == "running" && self.is_answer("getRestore", session);
        if let Some(asked) = asked.filter(|_| is_asked) {
            state["question"] = match asked {
                WaitsFor::People(_) => "people".into(),
                WaitsFor::Administrator(_) => "administrator".into(),
            };
        }
        Some(state)
    }
}

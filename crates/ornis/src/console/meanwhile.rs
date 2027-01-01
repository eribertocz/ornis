//! The console while the program does a task that nothing may follow, such as a restore or an opening (ARC-3.3): its page goes on
//! with the progress, and nothing else is done.

use super::behind::{Behind, Surroundings, Told};
use super::tasks::Tasks;
use ornis_console::{Person, Refusal};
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
            names: names.collect(),
        }
    }

    /// The task that nothing may follow holds the lock (ADM-7.1).
    pub(super) fn busy(&self) -> Refusal {
        Refusal::busy(self.tasks.busy(&self.doors.zone.zone(), None))
    }

    /// `Task` of the document for `person`.
    pub(super) fn state_of(&self, task: &str, person: &Person) -> Option<Value> {
        let named = |actor: &Actor| {
            let Actor::Person { issuer, subject } = actor else {
                return Value::Null;
            };
            let is_you = (issuer, subject) == (&person.issuer, &person.subject);
            let known = self.names.get(&(issuer.clone(), subject.clone()));
            let known = if is_you { Some(&person.name) } else { known };
            json!({ "name": known.unwrap_or(subject), "you": is_you })
        };
        self.tasks.state(task, &self.doors.zone.zone(), &named)
    }
}

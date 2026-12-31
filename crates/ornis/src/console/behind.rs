//! What is behind the console while the program follows the installation: the doors of its assistants, and what it knows.

use super::desk::Desk;
use super::entering::{Entrance, attempt};
use super::notices::Names;
use super::operations;
use super::pieces::Pieces;
use super::recorded::Heads;
use super::tasks::Tasks;
use crate::backup::{Backups, Maker};
use crate::office::Office;
use crate::opening;
use crate::pause::paused;
use crate::seals::SealWishes;
use ornis_access::ProductRole;
use ornis_catalog::{Catalog, Catalogs, Language, LogKey, log_message};
use ornis_clock::{Clock, HourOfDay, ZoneSource, instant};
use ornis_console::{
    Call, Facts, Fresh, Given, Look, NotSignedIn, Person, Program, Refusal, Returned, SignedIn, Unavailable,
};
use ornis_durable::{FileName, Level, Lock, LogLine};
use ornis_identity::Attempt;
use ornis_notices::{Role, Viewer};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::Actor;
use ornis_task::{Engine, LOCK_FILE};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

/// How long a service may take to be ready (PRC-2.6).
pub const READY_WITHIN: Duration = Duration::from_secs(120);

/// The clock, the zone and the randomness of the program.
#[derive(Clone)]
pub struct Surroundings {
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The time zone.
    pub zone: Arc<dyn ZoneSource + Send + Sync>,
    /// The source of randomness.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
}

/// What the console says of the installation.
#[derive(Clone, Debug)]
pub struct Told {
    /// The name of the organization.
    pub organization: String,
    /// The address of Ceyx.
    pub dashboards: String,
    /// The language of the installation.
    pub language: Language,
}

/// Everything that an operation reaches.
pub struct Behind {
    /// The clock, the zone and the randomness.
    pub doors: Surroundings,
    /// What the console says of the installation.
    pub facts: Told,
    /// Who signs persons in, and what is known of them.
    pub entrance: Box<dyn Entrance>,
    /// The services and the updater.
    pub office: Office,
    /// The engine of the tasks.
    pub engine: Engine,
    /// The backups, once the installation has them.
    pub backups: Option<Backups>,
    /// What makes one now.
    pub maker: Option<Maker>,
    /// The quiet hour, at which the next one is made.
    pub hour: HourOfDay,
    /// The state of each piece.
    pub pieces: Pieces,
    /// The long tasks.
    pub tasks: Tasks,
    /// Where the notices are.
    pub desk: Desk,
    /// The checks of INS-5.2.
    pub openings: opening::Desk,
    /// The texts that a value of a notice needs.
    pub catalogs: Catalogs,
    /// Where it is kept that nobody wants an outside copy.
    pub seals: Option<SealWishes>,
    /// How long a service may take to be ready ([`READY_WITHIN`]).
    pub patience: Duration,
    /// What was shown to a browser, that comes back with an order.
    pub shown: Shown,
}

/// What a browser gives back: its name of each notice, and the head of the record that it saw.
#[derive(Default)]
pub struct Shown {
    pub(super) names: Names,
    pub(super) heads: Heads,
}

/// The program that the console asks. Its copies are the same.
#[derive(Clone)]
pub struct Reached(pub Arc<Behind>);

impl Behind {
    /// `person` as who does something, in the record.
    pub(super) fn actor(person: &Person) -> Actor {
        Actor::Person {
            issuer: person.issuer.clone(),
            subject: person.subject.clone(),
        }
    }

    /// `person` as who sees the notices.
    pub(super) fn viewer(person: &Person) -> Viewer {
        let role = |role: &ProductRole| match role {
            ProductRole::Reader => Role::Reader,
            ProductRole::Author => Role::Author,
            ProductRole::Administrator => Role::Administrator,
            ProductRole::Auditor => Role::Auditor,
        };
        Viewer {
            person: ornis_notices::Person {
                issuer: person.issuer.clone(),
                subject: person.subject.clone(),
            },
            roles: person.roles.iter().map(role).collect(),
        }
    }

    /// The catalog of the language `code`.
    pub(super) fn catalog(&self, code: &str) -> Result<&Catalog, Refusal> {
        let language = Language::of_code(code).unwrap_or(Language::ENGLISH);
        self.catalogs.of(language).ok_or(Refusal::failed())
    }

    /// The lock of the tasks, when none runs (ADM-7.1).
    pub(super) fn alone(&self) -> Result<Lock, Refusal> {
        let file = FileName::new(LOCK_FILE).ok_or(Refusal::failed())?;
        let lock = self.engine.disk.lock(&file).map_err(|_| Refusal::failed())?;
        let busy = || Refusal::busy(self.tasks.busy(&self.doors.zone.zone()));
        lock.filter(|_| !self.engine.has_a_task()).ok_or_else(busy)
    }

    /// Whether a pause keeps the service `module` stopped (PRC-3.2).
    pub(super) fn is_paused(&self, module: &str) -> Result<bool, Refusal> {
        let pause = paused(self.engine.disk.as_ref()).map_err(|_| Refusal::failed())?;
        Ok(pause.is_some_and(|pause| pause.services.contains(module)))
    }

    /// The task `task`, which `call` has just begun.
    pub(super) fn begun(&self, task: TaskIdentifier, call: &Call) -> Result<Given, Refusal> {
        let task = task.to_string();
        let state = self.state_of(&task, &call.person).ok_or(Refusal::failed())?;
        Ok(Given::task(task, state))
    }

    fn state_of(&self, task: &str, person: &Person) -> Option<Value> {
        let named = |actor: &Actor| self.doer(actor, person);
        self.tasks.state(task, &self.doors.zone.zone(), &named)
    }
}

impl Program for Reached {
    type Attempt = Attempt;

    fn begin(&self, fresh: Option<&Person>) -> Result<(String, Attempt), Unavailable> {
        let attempt = attempt(self.0.doors.randomness.as_ref())?;
        let address = self.0.entrance.begin(&attempt, fresh)?;
        Ok((address, attempt))
    }

    fn finish(&self, attempt: Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn> {
        self.0.entrance.finish(&attempt, returned)
    }

    fn look(&self, person: &Person, why: Look) -> Result<Option<Person>, Unavailable> {
        self.0.entrance.look(person, why)
    }

    fn leave(&self, person: &Person) -> Option<String> {
        self.0.entrance.leave(person)
    }

    fn facts(&self) -> Facts {
        Facts {
            organization: self.0.facts.organization.clone(),
            // No door of this version asks the system for it.
            network: None,
            dashboards: self.0.facts.dashboards.clone(),
        }
    }

    fn language(&self) -> Language {
        self.0.facts.language
    }

    fn needs_confirmation(&self, call: &Call) -> Result<bool, Refusal> {
        operations::needs_confirmation(call)
    }

    fn answer(&self, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
        operations::answer(&self.0, call, fresh)
    }

    fn task(&self, task: &str, person: &Person) -> Option<Value> {
        self.0.state_of(task, person)
    }

    fn log(&self, identifier: TaskIdentifier, operation: &str, outcome: &str) {
        let values = [("operation", operation.to_owned()), ("outcome", outcome.to_owned())];
        self.0.engine.log.write(&LogLine {
            timestamp: instant::written(self.0.doors.clock.now()),
            level: Level::Info,
            message: log_message(LogKey::OPERATION, &values),
            task: Some(identifier.to_string()),
        });
    }
}

//! What is behind the console while the program follows the installation: the doors of its assistants, and what it knows.

use super::checked::CheckedFile;
use super::desk::Desk;
use super::driving::{Driver, Restoring};
use super::ended::Ended;
use super::entering::{Entrance, refusal_of};
use super::in_flight::InFlight;
use super::keys::NewKey;
use super::meant::Meant;
use super::meanwhile::Meanwhile;
use super::notices::Names;
use super::pieces::Pieces;
use super::recorded::Heads;
use super::seals::Sealing;
use super::tasks::Tasks;
use crate::backup::{Backups, Maker};
use crate::disks::Disks;
use crate::identity::PeopleError;
use crate::network::NamesAssistant;
use crate::office::Office;
use crate::opening;
use crate::pause::{Pauses, paused};
use crate::restore;
use crate::rotation::Rotations;
use crate::settings::Settings;
use ornis_access::ProductRole;
use ornis_catalog::{Catalog, Catalogs, Language};
use ornis_clock::{Clock, HourOfDay, Monotonic, ZoneSource};
use ornis_console::{Call, Given, Person, Refusal};
use ornis_durable::{FileName, Lock};
use ornis_local_call::Caller;
use ornis_notices::{Mail, Role, Viewer};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::Actor;
use ornis_task::{Assistants, Engine, LOCK_FILE};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a service may take to be ready (PRC-2.6).
pub const READY_WITHIN: Duration = Duration::from_secs(120);

/// How many times the task that holds the lock is looked for, and how long after the last time.
const TRIES: usize = 10;
const AGAIN: Duration = Duration::from_millis(20);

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
    /// That of the console itself.
    pub console: String,
    /// The language of the installation.
    pub language: Language,
}

/// The assistants that an order of the console runs: the same ones that the program has.
#[derive(Clone)]
pub struct Assistance {
    /// What builds each task again after a cut.
    pub all: Arc<dyn Assistants + Send + Sync>,
    /// The pause of Ornis.
    pub pauses: Option<Pauses>,
    /// The rotations.
    pub rotations: Option<Rotations>,
    /// The restores, and where one is asked for.
    pub restores: restore::Desk,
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
    /// The outside copy of the seals.
    pub seals: Option<Sealing>,
    /// The configuration, and where a change of it is recorded.
    pub settings: Settings,
    /// The way to the issuing helper, which has the root of the local authority.
    pub issuing: Option<Arc<dyn Caller>>,
    /// What the assistant of names knows, on a computer with the doors of its network.
    pub names: Option<NamesAssistant>,
    /// The disks that a person may choose.
    pub disks: Arc<dyn Disks>,
    /// The assistants that an order runs.
    pub assistance: Assistance,
    /// What sends a one-time link to its person, when a mail server is configured.
    pub mail: Option<Arc<dyn Mail>>,
    /// The new recovery key that waits for its group.
    pub new_key: NewKey,
    /// The clock of the waits.
    pub monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// How long a service may take to be ready ([`READY_WITHIN`]).
    pub patience: Duration,
    /// What was shown to a browser, that comes back with an order.
    pub shown: Arc<Shown>,
}

/// What a browser gives back: its name of each notice, and the head of the record that it saw.
#[derive(Default)]
pub struct Shown {
    pub(super) names: Names,
    pub(super) heads: Heads,
    /// The file that a session gave to be restored, also while that goes on.
    pub(super) checked: CheckedFile,
    /// Who drives the restore that goes on.
    pub(super) driver: Mutex<Driver>,
    /// Which archive each order that is being confirmed is about.
    pub(super) meant: Meant,
    /// The orders that are being done.
    pub(super) in_flight: InFlight,
}

/// The program that the console asks. Its copies are the same.
#[derive(Clone)]
pub enum Reached {
    /// It follows the installation.
    Whole(Arc<Behind>),
    /// It does a task that nothing may follow, such as a restore: only the progress is there.
    Meanwhile(Arc<Meanwhile>),
}

impl Reached {
    /// What stays of it during a task that nothing may follow.
    #[must_use]
    pub fn meanwhile(&self) -> Self {
        match self {
            Self::Whole(behind) => Self::Meanwhile(Arc::new(Meanwhile::of(behind))),
            Self::Meanwhile(_) => self.clone(),
        }
    }

    /// All of it, when it follows the installation.
    pub(super) fn whole(&self) -> Option<&Arc<Behind>> {
        match self {
            Self::Whole(behind) => Some(behind),
            Self::Meanwhile(_) => None,
        }
    }
}

/// Ends a task whose thread breaks, so that nobody waits for it for ever: the next start settles what it left.
struct EndsBroken(Tasks, TaskIdentifier);

impl Drop for EndsBroken {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.end(self.1, Ended::Failed(Box::new(Refusal::failed())));
        }
    }
}

impl Behind {
    /// The restore, as far as it is.
    pub(super) fn restoring(&self) -> Restoring<'_> {
        Restoring {
            doors: &self.doors,
            facts: &self.facts,
            tasks: &self.tasks,
            desk: &self.assistance.restores,
            shown: &self.shown,
            elapsed: self.monotonic.elapsed(),
        }
    }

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
        let is_free = !self.engine.has_a_task() && !self.tasks.has_begun();
        lock.filter(|_| is_free).ok_or_else(|| self.busy())
    }

    /// Another task runs now, and which one (ADM-7.1).
    pub(super) fn busy(&self) -> Refusal {
        self.busy_with(None)
    }

    /// The same for `task`, that did not begin because of it.
    pub(super) fn busy_beside(&self, task: TaskIdentifier) -> Refusal {
        self.busy_with(Some(task))
    }

    fn busy_with(&self, own: Option<TaskIdentifier>) -> Refusal {
        let zone = self.doors.zone.zone();
        let of_schedule = || self.maker.as_ref().and_then(Maker::doing);
        // One takes the lock a moment before it writes its journal.
        for _ in 0..TRIES {
            let found = self.tasks.busy(&zone, own);
            if let Some(task) = found.or_else(|| of_schedule().map(|doing| self.tasks.written_busy(doing, &zone))) {
                return Refusal::busy(Some(task));
            }
            std::thread::sleep(AGAIN);
        }
        Refusal::busy(None)
    }

    /// Why a change of the people was refused.
    pub(super) fn refusal_of(&self, error: &PeopleError) -> Refusal {
        refusal_of(error, || self.busy())
    }

    /// Whether a pause keeps the service `module` stopped (PRC-3.2).
    pub(super) fn is_paused(&self, module: &str) -> Result<bool, Refusal> {
        let pause = paused(self.engine.disk.as_ref()).map_err(|_| Refusal::failed())?;
        Ok(pause.is_some_and(|pause| pause.services.contains(module)))
    }

    /// Do `work`, that of `task`, in a thread called `name`; without one the task never began. One that breaks ends its task.
    pub(super) fn in_a_thread(
        &self,
        task: TaskIdentifier,
        name: &str,
        work: impl FnOnce() + Send + 'static,
    ) -> Result<(), Refusal> {
        let broken = EndsBroken(self.tasks.clone(), task);
        let whole = move || {
            let _broken = broken;
            work();
        };
        let begun = std::thread::Builder::new().name(name.to_owned()).spawn(whole);
        begun.map(drop).map_err(|_| {
            self.tasks.forget(task);
            Refusal::failed()
        })
    }

    /// The task `task`, which `call` has just begun.
    pub(super) fn begun(&self, task: TaskIdentifier, call: &Call) -> Result<Given, Refusal> {
        let task = task.to_string();
        let state = self.state_of(&task, &call.person).ok_or(Refusal::failed())?;
        Ok(Given::task(task, state))
    }

    pub(super) fn state_of(&self, task: &str, person: &Person) -> Option<Value> {
        let named = |actor: &Actor| self.doer(actor, person);
        let zone = self.doors.zone.zone();
        let of_schedule = || {
            let work = self.maker.as_ref()?.work(task)?;
            Some(self.tasks.state_of_work(&work, &zone, &named))
        };
        self.tasks.state(task, &zone, &named).or_else(of_schedule)
    }
}

#[cfg(test)]
mod tests {
    use super::{EndsBroken, Tasks};
    use ornis_clock::FixedClock;
    use ornis_durable::SimulatedDisk;
    use ornis_random::{SystemRandomness, TaskIdentifier};
    use ornis_record::Actor;
    use std::sync::Arc;

    #[test]
    #[allow(clippy::expect_used, clippy::panic, reason = "a test: the thread has to break")]
    fn adm_7_1_a_task_whose_thread_breaks_has_ended() {
        let clock = Arc::new(FixedClock::at_unix_seconds(0));
        for breaks in [false, true] {
            let tasks = Tasks::new(Arc::new(SimulatedDisk::new()), clock.clone(), Default::default());
            let task = TaskIdentifier::draw(&SystemRandomness).expect("random");
            tasks.begin((task, "keys"), Actor::ORNIS, None);
            let broken = EndsBroken(tasks.clone(), task);
            let worked = std::thread::spawn(move || {
                let _broken = broken;
                assert!(!breaks, "on purpose");
            });
            assert_eq!(worked.join().is_err(), breaks);
            // One that did not break says its own end.
            assert_eq!(tasks.has_begun(), !breaks);
        }
    }
}

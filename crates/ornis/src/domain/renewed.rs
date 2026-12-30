//! How a service receives its new certificate (DLV-6.6): with the signal that ends no connection where its release sheet
//! has it, and otherwise with a restart at the quiet hour (PRC-4.1).

use crate::network::Renewed;
use crate::office::Office;
use crate::pause::{CEYX, renew_page};
use crate::state::State;
use crate::updater_call::Action;
use ornis_module::{Hold, Hosted, NewCertificate};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_schedule::{Decision, Memory, QuietTime, Work, decide};
use ornis_services::Phase;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// The restart of `identifier`, which pauses whoever uses the service.
const fn restart(identifier: &'static str) -> Work {
    Work {
        identifier,
        pauses: true,
        every_days: 1,
    }
}

/// The restart of each service, by the name of its folders. The console has none: it reads its own certificate.
const RESTARTS: [(&str, Work); 4] = [
    ("ceyx", restart("certificate-ceyx")),
    ("provider", restart("certificate-provider")),
    ("accipiter", restart("certificate-accipiter")),
    ("nucifraga", restart("certificate-nucifraga")),
];

/// A restart that goes on in its thread, or that ended.
struct Restarting {
    /// Whether the service started again, once it is known.
    is_done: Option<bool>,
    /// Whether another certificate came meanwhile, which the service may not have read.
    is_late: bool,
}

/// What each restart did, by the name of the folders of its service.
type Results = Arc<Mutex<BTreeMap<&'static str, Restarting>>>;

fn locked(results: &Results) -> MutexGuard<'_, BTreeMap<&'static str, Restarting>> {
    results.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The services that have to take a new certificate.
pub struct Restarts {
    office: Office,
    randomness: Arc<dyn Randomness + Send + Sync>,
    results: Results,
}

/// Whether a task holds `service` now, or nobody can say it.
fn is_held(service: &Hosted) -> bool {
    match std::fs::read(&service.hold) {
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        Ok(bytes) => {
            let hold: Result<Hold, _> = serde_json::from_slice(&bytes);
            let held = |hold: &Hold| {
                service
                    .held_as
                    .as_ref()
                    .is_some_and(|name| hold.services.contains(name))
            };
            hold.as_ref().map_or(true, held)
        }
    }
}

impl Restarts {
    /// Those of the services of `office`.
    pub fn new(office: Office, randomness: Arc<dyn Randomness + Send + Sync>) -> Self {
        Self {
            office,
            randomness,
            results: Results::default(),
        }
    }

    fn reload(&self, service: &Hosted) -> bool {
        let task = TaskIdentifier::draw(self.randomness.as_ref());
        task.is_ok_and(|task| self.office.act(task, &service.service, Action::Reload).is_ok())
    }

    /// Restart `service`, of the folders `name`, in a thread of its own: its clean stop may take minutes, and nothing else
    /// waits for it. The next look reads what it did.
    fn restart(&self, name: &'static str, service: &Hosted) {
        let Ok(task) = TaskIdentifier::draw(self.randomness.as_ref()) else {
            return;
        };
        let going = Restarting {
            is_done: None,
            is_late: false,
        };
        locked(&self.results).insert(name, going);
        let (office, results, unit) = (self.office.clone(), self.results.clone(), service.service.clone());
        let restarting = move || {
            let is_done = office.act(task, &unit, Action::Restart).is_ok();
            if let Some(going) = locked(&results).get_mut(name) {
                going.is_done = Some(is_done && !going.is_late);
            }
        };
        let thread = std::thread::Builder::new().name("restart".to_owned());
        if thread.spawn(restarting).is_err() {
            locked(&self.results).remove(name);
        }
    }

    /// Follow the services that were `renewed`, and those that did not take their certificate yet: each is remembered with
    /// the schedule until it started, or read it, after its new certificate was in its place.
    pub fn follow(&self, renewed: &[Renewed], state: &mut State, now: SystemTime, quiet: QuietTime<'_>) {
        let before = state.memory.clone();
        for renewed in renewed {
            if renewed.owner == CEYX
                && let Ok(task) = TaskIdentifier::draw(self.randomness.as_ref())
            {
                renew_page(&self.office, task);
            }
            self.remember(renewed, &mut state.memory, now, quiet);
        }
        for (name, restart) in &RESTARTS {
            if state.memory.knows(restart) && self.is_taken((name, restart), &mut state.memory, now, quiet) {
                state.memory.forget(restart);
            }
        }
        if state.memory != before {
            // On a full disk it is only in the memory until the next change.
            let _kept = state.memory.keep(state.disk.as_ref());
        }
    }

    /// Remember in `memory` that a service was `renewed`. One that had no certificate, or whose certificate nobody knows,
    /// does not wait for the `quiet` hour.
    fn remember(&self, renewed: &Renewed, memory: &mut Memory, now: SystemTime, quiet: QuietTime<'_>) {
        let Some((name, restart)) = RESTARTS.iter().find(|(name, _)| *name == renewed.owner) else {
            return;
        };
        memory.ask(restart, renewed.before.unwrap_or(now), now, quiet);
        let mut results = locked(&self.results);
        match results.get_mut(name) {
            Some(going) if going.is_done.is_none() => going.is_late = true,
            // What it did was for the certificate of before.
            _ => drop(results.remove(name)),
        }
    }

    /// Let the service of the folders `name` take its certificate when nobody notices, or at its hour, or when the one that
    /// it shows ends before that hour: whether it has it.
    fn is_taken(
        &self,
        (name, restart): (&'static str, &Work),
        memory: &mut Memory,
        now: SystemTime,
        quiet: QuietTime<'_>,
    ) -> bool {
        let last = locked(&self.results).get(name).map(|going| going.is_done);
        match last {
            // It goes on.
            Some(None) => return false,
            Some(Some(true)) => {
                locked(&self.results).remove(name);
                return true;
            }
            Some(Some(false)) | None => {}
        }
        let services = self.office.services.modules();
        // One that cannot be read now may be there at the next look.
        let Some((_, service)) = services.iter().find(|(module, _)| module == name) else {
            return false;
        };
        let Some(how) = service.new_certificate else {
            return true;
        };
        let status = self.office.services.manager.status(&service.service);
        let runs = match status.map(|status| status.phase) {
            Ok(Phase::Running) => true,
            // Whatever starts it, it reads the certificate that is in its place; but a restart that stopped it and did not
            // start it again has to end.
            Ok(Phase::Stopped | Phase::Failed) if last.is_none() => return true,
            Ok(Phase::Stopped | Phase::Failed) => false,
            // It may have read the one before, or nobody knows what it does.
            Ok(Phase::Starting) | Err(_) => return false,
        };
        if runs && how == NewCertificate::Signal && self.reload(service) {
            return true;
        }
        let remembered = memory.of(restart, now, quiet);
        let is_now = match decide(restart, &remembered, now, quiet) {
            Decision::Run { .. } => true,
            Decision::Wait { until, .. } => remembered.ends.is_some_and(|ends| ends <= until),
        };
        if (is_now || !runs) && !is_held(service) {
            self.restart(name, service);
        }
        false
    }
}

//! How a service receives its new certificate (DLV-6.6): with the signal that ends no connection where its release sheet
//! has it, and otherwise with a restart at the quiet hour (PRC-4.1).

use crate::network::Renewed;
use crate::office::Office;
use crate::state::State;
use crate::updater_call::Action;
use ornis_module::{Hold, Hosted, NewCertificate};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_schedule::{Decision, Memory, QuietTime, Work, decide};
use ornis_services::Phase;
use std::sync::Arc;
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

/// The services that have to take a new certificate.
pub struct Restarts {
    office: Office,
    randomness: Arc<dyn Randomness + Send + Sync>,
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
        Self { office, randomness }
    }

    fn act(&self, service: &Hosted, action: Action) -> bool {
        let task = TaskIdentifier::draw(self.randomness.as_ref());
        task.is_ok_and(|task| self.office.act(task, &service.service, action).is_ok())
    }

    /// Restart `service` in a thread of its own: its clean stop may take minutes, and nothing else waits for it.
    fn restart(&self, service: &Hosted) -> bool {
        let Ok(task) = TaskIdentifier::draw(self.randomness.as_ref()) else {
            return false;
        };
        let (office, name) = (self.office.clone(), service.service.clone());
        let restarting = move || {
            // One that does not start again is told by the watch of the services (PRC-2.6).
            let _done = office.act(task, &name, Action::Restart);
        };
        let thread = std::thread::Builder::new().name("restart".to_owned());
        thread.spawn(restarting).is_ok()
    }

    /// Follow the services that were `renewed`, and restart those whose hour came; what is left is kept with the schedule.
    pub fn follow(&self, renewed: &[Renewed], state: &mut State, now: SystemTime, quiet: QuietTime<'_>) {
        let before = state.memory.clone();
        for renewed in renewed {
            self.renewed(renewed, &mut state.memory, now, quiet);
        }
        self.look(&mut state.memory, now, quiet);
        if state.memory != before {
            // On a full disk it is only in the memory until the next change.
            let _kept = state.memory.keep(state.disk.as_ref());
        }
    }

    /// The certificate of a service was `renewed`: tell it now when nobody notices, or remember its restart in `memory`
    /// for the next `quiet` hour.
    pub fn renewed(&self, renewed: &Renewed, memory: &mut Memory, now: SystemTime, quiet: QuietTime<'_>) {
        let services = self.office.services.modules();
        let service = services.iter().find(|(name, _)| *name == renewed.owner);
        let restart = RESTARTS.iter().find(|(name, _)| *name == renewed.owner);
        let (Some((_, service)), Some((_, restart))) = (service, restart) else {
            return;
        };
        let Some(how) = service.new_certificate else { return };
        let status = self.office.services.manager.status(&service.service);
        if !status.is_ok_and(|status| status.phase == Phase::Running) {
            // It reads it when it starts.
            return;
        }
        if how == NewCertificate::Signal && self.act(service, Action::Reload) {
            memory.forget(restart);
            return;
        }
        let next = match decide(restart, &memory.of(restart, now, quiet), now, quiet) {
            Decision::Run { .. } => now,
            Decision::Wait { until, .. } => until,
        };
        // Until then the service would show one that has ended.
        if renewed.before.is_none_or(|before| before <= next) && !is_held(service) && self.restart(service) {
            memory.forget(restart);
        }
    }

    /// Restart the services whose quiet hour came.
    pub fn look(&self, memory: &mut Memory, now: SystemTime, quiet: QuietTime<'_>) {
        for (name, restart) in &RESTARTS {
            if !memory.knows(restart) {
                continue;
            }
            let decided = decide(restart, &memory.of(restart, now, quiet), now, quiet);
            if !matches!(decided, Decision::Run { .. }) {
                continue;
            }
            let services = self.office.services.modules();
            let service = services.iter().find(|(module, _)| module == name);
            // One that is gone needs none, and one that a task holds waits for the next hour, or starts with it.
            let is_done = service.is_none_or(|(_, service)| !is_held(service) && self.restart(service));
            if is_done {
                memory.forget(restart);
            }
        }
    }
}

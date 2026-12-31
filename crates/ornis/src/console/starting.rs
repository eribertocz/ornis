//! Starting again a service that does not answer (ADM-2.8, PRC-2.6): that one, and no other.

use super::behind::Behind;
use super::tasks::Ended;
use crate::updater_call::Action;
use ornis_catalog::{ErrorKey, Key};
use ornis_clock::Deadline;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_durable::FileName;
use ornis_findings::Code;
use ornis_module::Hosted;
use ornis_random::TaskIdentifier;
use ornis_task::LOCK_FILE;
use std::time::Duration;

/// How long a service may take to be ready (PRC-2.6).
const LONGEST: Duration = Duration::from_secs(120);
/// How often it is looked at.
const LOOK: Duration = Duration::from_millis(250);

/// The service `module` did not start.
fn down(behind: &Behind, module: &str) -> Refusal {
    let zone = behind.doors.zone.zone();
    let cause = behind.catalogs.of(ornis_catalog::Language::ENGLISH);
    let cause = cause.map(|catalog| catalog.render(&ornis_catalog::Message::new(Key::SERVICE_DOWN_UNKNOWN)));
    Refusal::new(500)
        .with_code(Code::ServiceDown.as_str())
        .with_text(ErrorKey::SERVICE_DOWN.identifier())
        .with("service", crate::service_watch::known_name(module))
        .with("time", zone.written(behind.doors.clock.now()))
        .with("cause", cause.unwrap_or_default())
}

/// `startService`.
pub(super) fn start(behind: &std::sync::Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let module = call.value("service").to_owned();
    // Only those of this installation have a name here; `ornis` is the one that answers.
    let found = behind.pieces.hosted().into_iter().find(|(known, _)| *known == module);
    let (_, hosted) = found.ok_or(Refusal::absent())?;
    let zone = behind.doors.zone.zone();
    let busy = || Refusal::busy(behind.tasks.busy(&zone));
    let file = FileName::new(LOCK_FILE).ok_or(Refusal::failed())?;
    let lock = behind.engine.disk.lock(&file).map_err(|_| Refusal::failed())?;
    let lock = lock.filter(|_| !behind.engine.has_a_task()).ok_or_else(busy)?;
    let task = TaskIdentifier::draw(behind.doors.randomness.as_ref()).map_err(|_| Refusal::failed())?;
    behind.tasks.begin(task, "service_start", Behind::actor(&call.person));
    let own = behind.clone();
    let work = move || {
        let is_ready = started(&own, task, &hosted, lock);
        let ended = if is_ready {
            Ended::Finished { backup: None }
        } else {
            Ended::Failed(Box::new(down(&own, &module)))
        };
        own.pieces.look();
        own.tasks.end(task, ended);
    };
    let begun = std::thread::Builder::new().name("start-service".to_owned()).spawn(work);
    if begun.is_err() {
        behind.tasks.forget(task);
        return Err(Refusal::failed());
    }
    behind.begun(task, call)
}

/// Start `hosted`, and wait until it is ready. The lock is given back as soon as the service manager has the order: from then
/// on it is a service like the others.
fn started(behind: &Behind, task: TaskIdentifier, hosted: &Hosted, lock: ornis_durable::Lock) -> bool {
    let ordered = behind.office.act(task, &hosted.service, Action::Restart);
    drop(lock);
    let end = Deadline::after(LONGEST);
    while ordered.is_ok() && end.remaining().is_some() {
        if behind.office.services.manager.is_ready(hosted) {
            return true;
        }
        std::thread::sleep(LOOK);
    }
    false
}

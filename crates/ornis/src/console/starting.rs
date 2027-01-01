//! Starting again a service that does not answer (ADM-2.8, PRC-2.6): that one, and no other.

use super::behind::Behind;
use super::ended::{Ended, Made};
use crate::service_watch::DownService;
use crate::updater_call::Action;
use ornis_catalog::Catalog;
use ornis_clock::Deadline;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_module::{Hold, Hosted};
use ornis_random::TaskIdentifier;
use ornis_services::read_foreign;
use std::time::{Duration, SystemTime};

/// The most bytes of a mark: the number of a process.
const LONGEST_MARK: u64 = 64;
/// How often it is looked at.
const LOOK: Duration = Duration::from_millis(250);

/// The service `hosted` of `module` did not start: why, in the language `code`.
fn down(behind: &Behind, (module, hosted): (&str, &Hosted), code: &str) -> Refusal {
    let down = DownService {
        module: module.to_owned(),
        since: behind.doors.clock.now(),
        cause: behind.pieces.cause_of(hosted),
    };
    let told = |catalog: &Catalog| super::backing::told_of(&down.message(catalog, &behind.doors.zone.zone()));
    behind.catalog(code).map_or(Refusal::failed(), told)
}

/// The mark that says that `hosted` is ready, as its host wrote it.
fn mark_of(hosted: &Hosted) -> Option<(SystemTime, Vec<u8>)> {
    let mark = hosted.ready_mark();
    let written = std::fs::symlink_metadata(&mark).and_then(|file| file.modified()).ok()?;
    Some((written, read_foreign(&mark, LONGEST_MARK).ok()??))
}

/// Whether a task holds the service `module`, whose place it is in `hosted` (PRC-7.3). What cannot be read does.
fn is_held(module: &str, hosted: &Hosted) -> bool {
    match std::fs::read(&hosted.hold) {
        Ok(bytes) => serde_json::from_slice::<Hold>(&bytes).map_or(true, |hold| hold.services.contains(module)),
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

/// `startService`.
pub(super) fn start(behind: &std::sync::Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let module = call.value("service").to_owned();
    // Only those of this installation have a name here; `ornis` is the one that answers.
    let found = behind.pieces.hosted().into_iter().find(|(known, _)| *known == module);
    let (_, hosted) = found.ok_or(Refusal::absent())?;
    let lock = behind.alone()?;
    // What a person paused, a person resumes, and what a task holds, the task starts (ADM-2.8). One that works is not started again.
    if behind.is_paused(&module)? || is_held(&module, &hosted) || behind.pieces.works(&hosted) {
        return Err(Refusal::absent());
    }
    let task = TaskIdentifier::draw(behind.doors.randomness.as_ref()).map_err(|_| Refusal::failed())?;
    let end = behind.doors.clock.now().checked_add(behind.patience);
    behind
        .tasks
        .begin((task, "service_start"), Behind::actor(&call.person), end);
    let (own, language) = (behind.clone(), call.language.clone());
    let work = move || {
        let is_ready = started(&own, task, &hosted);
        let ended = if is_ready {
            Ended::Finished(Made::default())
        } else {
            Ended::Failed(Box::new(down(&own, (&module, &hosted), &language)))
        };
        own.pieces.look();
        // Nothing else began while this one went on (ADM-7.1).
        drop(lock);
        own.tasks.end(task, ended);
    };
    let begun = std::thread::Builder::new().name("start-service".to_owned()).spawn(work);
    if begun.is_err() {
        behind.tasks.forget(task);
        return Err(Refusal::failed());
    }
    behind.begun(task, call)
}

/// Start `hosted`, and wait until its host says that it is ready: a mark of before the order says nothing.
fn started(behind: &Behind, task: TaskIdentifier, hosted: &Hosted) -> bool {
    let before = mark_of(hosted);
    let ordered = behind.office.act(task, &hosted.service, Action::Restart);
    let end = Deadline::after(behind.patience);
    while ordered.is_ok() && end.remaining().is_some() {
        let is_new = hosted.probe.is_none() || mark_of(hosted) != before;
        if is_new && behind.office.services.manager.is_ready(hosted) {
            return true;
        }
        std::thread::sleep(LOOK);
    }
    false
}

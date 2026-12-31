//! "Back up now" (BKP-1.2): the order begins the backup and answers at once with its task (ARC-3.3).

use super::behind::Behind;
use super::home::folder_of;
use super::tasks::Ended;
use crate::backup::NotMade;
use ornis_catalog::ErrorKey;
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_random::TaskIdentifier;
use ornis_task::Failure;
use serde_json::json;

/// `bytes` as a person reads them: a whole number of megabytes, or gigabytes, which are what a disk is sold with.
fn size(bytes: u64) -> String {
    const MEGA: u64 = 1_000_000;
    const GIGA: u64 = 1_000 * MEGA;
    if bytes >= GIGA {
        format!("{} GB", bytes.div_ceil(GIGA))
    } else {
        format!("{} MB", bytes.div_ceil(MEGA))
    }
}

/// What a person reads of `failure`.
pub(super) fn told(failure: &Failure) -> Refusal {
    const FAILED: u16 = 500;
    match failure {
        Failure::Error(error) => {
            let refusal = Refusal::new(FAILED).with_text(error.key().identifier());
            let refusal = error.code().map_or(refusal.clone(), |code| refusal.with_code(code));
            error
                .values()
                .fold(refusal, |refusal, (name, value)| refusal.with(name, value))
        }
        Failure::NoRoom { code, needed, free } => {
            let refusal = Refusal::new(FAILED).with_text(ErrorKey::TASK_NO_ROOM.identifier());
            let refusal = code.map_or(refusal.clone(), |code| refusal.with_code(code));
            refusal.with("needed", size(*needed)).with("free", size(*free))
        }
        Failure::Disk(_) => failure.key().map_or(Refusal::failed(), |key| {
            Refusal::new(FAILED).with_text(key.identifier())
        }),
    }
}

/// `startBackup`.
pub(super) fn start(behind: &Behind, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let zone = behind.doors.zone.zone();
    let busy = || Refusal::busy(behind.tasks.busy(&zone));
    let maker = behind.maker.as_ref().ok_or(Refusal::failed())?;
    if behind.engine.has_a_task() {
        return Err(busy());
    }
    let kept = behind.backups.as_ref().ok_or(Refusal::failed())?.doors.kept.clone();
    if kept.now().folder.is_none() {
        // The first start does not end without one.
        return Err(Refusal::failed());
    }
    let task = TaskIdentifier::draw(behind.doors.randomness.as_ref()).map_err(|_| Refusal::failed())?;
    let (actor, tasks) = (Behind::actor(&call.person), behind.tasks.clone());
    tasks.begin(task, "backup", actor.clone());
    let end = move |made: &Result<crate::backup::KeptBackup, NotMade>| {
        let ended = match made {
            Ok(made) => Ended::Finished {
                backup: Some(json!({ "bytes": made.bytes, "folder": folder_of(&kept.now()) })),
            },
            Err(NotMade::Failed(failure)) => Ended::Failed(Box::new(told(failure))),
            Err(NotMade::Busy) => Ended::Failed(Box::new(Refusal::busy(None))),
            Err(NotMade::NotReady) => Ended::Failed(Box::new(Refusal::failed())),
        };
        tasks.end(task, ended);
    };
    if !maker.make(actor, task, Box::new(end)) {
        behind.tasks.forget(task);
        return Err(busy());
    }
    behind.begun(task, call)
}

//! "Back up now" (BKP-1.2): the order begins the backup and answers at once with its task (ARC-3.3).

use super::behind::Behind;
use super::ended::{Ended, Made};
use super::home::folder_of;
use super::keys::system_of;
use crate::backup::NotMade;
use ornis_access::ConfirmedAction;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Actor, NewEntry, Target};
use ornis_task::Failure;
use serde_json::{Value, json};
use std::sync::{Arc, PoisonError};

const FAILED: u16 = 500;
/// The kind of the task that makes the last backup.
const UNINSTALL: &str = "uninstall";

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

/// `error` as a person reads it.
pub(super) fn told_of(error: &ErrorMessage) -> Refusal {
    let refusal = Refusal::new(FAILED).with_text(error.key().identifier());
    let refusal = error.code().map_or(refusal.clone(), |code| refusal.with_code(code));
    error
        .values()
        .fold(refusal, |refusal, (name, value)| refusal.with(name, value))
}

/// What a person reads of `failure`.
pub(super) fn told(failure: &Failure) -> Refusal {
    match failure {
        Failure::Error(error) => told_of(error),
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
pub(super) fn start(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    make(behind, call, "backup")
}

/// Whether `uninstall` is confirmed: always.
pub(super) fn confirms_uninstall(behind: &Arc<Behind>, _: &Call) -> Result<bool, Refusal> {
    behind.maker.as_ref().map(|_| true).ok_or(Refusal::failed())
}

/// `uninstall` (ADM-8.1): the last backup. Everything else is done on the computer of Ornis, by an administrator of it.
pub(super) fn uninstall(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    let action = ConfirmedAction::Uninstall;
    drop(behind.entrance.authorize(action, &call.person, fresh)?);
    make(behind, call, UNINSTALL)
}

/// What the page of a backup of `kind` shows of it: an uninstalling goes on with the step of the `system` of the installation.
fn made_as(kind: &str, bytes: u64, (folder, system): (Value, &str)) -> Made {
    if kind == UNINSTALL {
        return Made {
            last_step: Some(json!({ "folder": folder, "system": system })),
            ..Made::default()
        };
    }
    Made {
        backup: Some(json!({ "bytes": bytes, "folder": folder })),
        ..Made::default()
    }
}

impl Behind {
    /// Write that `actor` asked for it, which reaches the other administrators (ACS-3.7): afterwards nobody can be told.
    fn record_uninstall(&self, actor: Actor, task: TaskIdentifier) -> Result<(), Refusal> {
        let entry = NewEntry {
            actor,
            action: Action::UninstallRequested,
            target: Target::new(),
            task,
        };
        let mut record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let written = record.append(self.doors.clock.as_ref(), entry);
        written.map(drop).map_err(|_| Refusal::failed())
    }
}

/// Make a backup as the task `kind`.
fn make(behind: &Arc<Behind>, call: &Call, kind: &'static str) -> Result<Given, Refusal> {
    let maker = behind.maker.as_ref().ok_or(Refusal::failed())?;
    // Also one that has no journal holds the lock (ADM-7.1). The backup takes it once the task is marked as begun, so that two orders
    // never begin both.
    let alone = behind.alone()?;
    let kept = behind.backups.as_ref().ok_or(Refusal::failed())?.doors.kept.clone();
    if kept.now().folder.is_none() {
        // The first start does not end without one.
        return Err(Refusal::failed());
    }
    let task = TaskIdentifier::draw(behind.doors.randomness.as_ref()).map_err(|_| Refusal::failed())?;
    let system = system_of(behind.office.layout());
    let (actor, tasks, own) = (Behind::actor(&call.person), behind.tasks.clone(), behind.clone());
    if kind == UNINSTALL {
        behind.record_uninstall(actor.clone(), task)?;
    }
    tasks.begin((task, kind), actor.clone(), None);
    drop(alone);
    let end = move |made: &Result<crate::backup::KeptBackup, NotMade>| {
        let ended = match made {
            Ok(made) => Ended::Finished(made_as(kind, made.bytes, (folder_of(&kept.now()), system))),
            Err(NotMade::Failed(failure)) => Ended::Failed(Box::new(told(failure))),
            Err(NotMade::Busy | NotMade::Held) => Ended::Failed(Box::new(own.busy_beside(task))),
            Err(NotMade::NotReady) => Ended::Failed(Box::new(Refusal::failed())),
        };
        tasks.end(task, ended);
    };
    if !maker.make(actor, task, Box::new(end)) {
        behind.tasks.forget(task);
        return Err(behind.busy());
    }
    behind.begun(task, call)
}

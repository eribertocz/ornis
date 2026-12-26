//! The steps of a backup (BKP-1): each brings the same end whatever an interruption left.

use super::call::{Ask, ask};
use super::doors::{BackupDoors, FAILED, OWN_PART, failure_of, incomplete};
use super::kept::{Ended, KeptBackup};
use super::plan::{How, Plan};
use super::stream::{Reading, Writing};
use crate::updater_call::Action;
use ornis_backup::{BackupInstant, FileDigest, Kept, PROVIDER, to_delete};
use ornis_durable::{Disk, DiskError, FileName};
use ornis_findings::Code;
use ornis_module::Owner;
use ornis_random::TaskIdentifier;
use ornis_release_sheet::BackupWhile;
use ornis_services::Phase;
use ornis_task::{Context, Failure, ServiceName, Step};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The name of a backup until it is good: it is of nobody else, because the folder is the one that was chosen.
pub const UNFINISHED: &str = "ornis-backup.unfinished";

pub(super) fn unfinished() -> Result<FileName, DiskError> {
    FileName::new(UNFINISHED).ok_or(DiskError::Refused)
}

/// What the steps of one backup share.
pub(super) struct Making {
    pub doors: BackupDoors,
    pub plan: Plan,
    /// The backup that was written and checked, until `keep` keeps it.
    pub made: Mutex<Option<KeptBackup>>,
}

impl Making {
    fn made(&self) -> Option<KeptBackup> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The names by which the services of the plan are held.
    fn held(&self) -> Vec<ServiceName> {
        let services = self.plan.services.iter();
        services
            .filter_map(|service| ServiceName::new(&service.module))
            .collect()
    }

    fn forget_unfinished(&self) -> Result<(), Failure> {
        // A disk that is no longer there keeps what it has: the next backup writes over it.
        let Ok((_, disk)) = self.doors.folder() else {
            return Ok(());
        };
        Ok(disk.remove(&unfinished()?)?)
    }
}

/// A step whose parts are functions: what each does is beside its name.
pub(super) struct Named {
    pub identifier: &'static str,
    pub making: Arc<Making>,
    pub is_pausing: bool,
    pub check: fn(&Making) -> Vec<Failure>,
    pub apply: fn(&Making, TaskIdentifier) -> Result<(), Failure>,
    pub undo: fn(&Making, TaskIdentifier) -> Result<(), Failure>,
}

impl Step for Named {
    fn identifier(&self) -> &'static str {
        self.identifier
    }

    fn services(&self) -> Vec<ServiceName> {
        if self.is_pausing {
            self.making.held()
        } else {
            Vec::new()
        }
    }

    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        (self.check)(&self.making)
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.apply)(&self.making, context.task())
    }

    /// Each part proves by itself what it did before it says that it is done.
    fn verify(&self, _: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.undo)(&self.making, context.task())
    }
}

const fn nothing_to_check(_: &Making) -> Vec<Failure> {
    Vec::new()
}

const fn nothing_to_undo(_: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    Ok(())
}

/// The folder is there, before anything stops.
fn check_folder(making: &Making) -> Vec<Failure> {
    making.doors.folder().err().into_iter().collect()
}

/// Stop the services, the last that starts first, once it is written which ones have to start again. What starts them is
/// not a step: they are held until the task has ended.
fn pause(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let manager = &making.doors.office.services.manager;
    let runs = |service: &&super::plan::Paused| {
        let status = manager.status(&service.hosted.service);
        // One that somebody stopped stays so.
        !status.is_ok_and(|status| status.phase == Phase::Stopped)
    };
    let running: Vec<String> = making
        .plan
        .services
        .iter()
        .filter(runs)
        .map(|service| service.module.clone())
        .collect();
    if !running.is_empty() {
        making.doors.kept.change(|kept| {
            // Those of a pause that a cut left still wait.
            let left = running.into_iter().filter(|module| !kept.paused.contains(module));
            let left: Vec<String> = left.collect();
            kept.paused.extend(left);
        })?;
    }
    for service in making.plan.services.iter().rev() {
        let name = &service.hosted.service;
        let stopped = making.doors.act(task, name, Action::Stop);
        stopped.map_err(|_| incomplete(&service.module))?;
        let has_ended = manager.has_ended(name).unwrap_or(false);
        has_ended.then_some(()).ok_or_else(|| incomplete(&service.module))?;
    }
    Ok(())
}

/// Let each module, and the provider while it is on, put its state in its exchange folder, and verify it.
fn copy(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let doors = &making.doors;
    let empty = |name: &str| {
        let module = name.to_owned();
        doors.ask_for(task, &Ask::Empty { module }, name).map(drop)
    };
    if doors.office.layout().provider_settings().exists() {
        empty(PROVIDER)?;
        doors.run(task, &Owner::Provider.command("export"))?;
    }
    for module in &making.plan.modules {
        let name = module.owner.as_str();
        empty(name)?;
        match module.how {
            How::Copy => {
                let module = name.to_owned();
                doors.ask_for(task, &Ask::Copy { module }, name)?;
            }
            How::Command(when) => {
                let opened = making
                    .plan
                    .paused(module.owner)
                    .filter(|_| when == BackupWhile::Running);
                if let Some(service) = opened {
                    doors.open(task, name, &service.hosted)?;
                }
                doors.run(task, &module.owner.command("backup"))?;
                if let Some(service) = opened {
                    close(making, task, service)?;
                }
            }
        }
        doors.run(task, &module.owner.command("verify_backup"))?;
    }
    Ok(())
}

/// End what [`BackupDoors::open`] began.
fn close(making: &Making, task: TaskIdentifier, service: &super::plan::Paused) -> Result<(), Failure> {
    let failed = |_| incomplete(&service.module);
    making
        .doors
        .act(task, &service.hosted.service, Action::Stop)
        .map_err(failed)?;
    making.doors.permit(task, Vec::new()).map_err(failed)
}

/// Stop what a failure or a cut left running, and empty the exchange folders.
fn forget_copies(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let doors = &making.doors;
    let manager = &doors.office.services.manager;
    let provider = [Owner::Provider.command("export")];
    let services = making
        .plan
        .services
        .iter()
        .rev()
        .map(|service| service.hosted.service.clone());
    for service in making.plan.commands().into_iter().chain(provider).chain(services) {
        if !manager.has_ended(&service).unwrap_or(true) {
            doors.act(task, &service, Action::Stop).map_err(|_| FAILED)?;
        }
    }
    if making.plan.pauses() {
        doors.permit(task, Vec::new()).map_err(|_| FAILED)?;
    }
    doors.ask(task, &Ask::Clear {}).map(drop).map_err(|_| FAILED)
}

/// Write what the helper gives, and let it read it again and check every checksum (BKP-1.6).
fn write(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let doors = &making.doors;
    let (folder, disk) = doors.folder()?;
    let failed = |error| failure_of(error, OWN_PART);
    let mut writing = Writing::new(doors.volumes.create(&folder.path, &unfinished()?)?);
    let answer = ask(doors.helper.as_ref(), task, &Ask::Backup {}, &mut writing);
    let (bytes, sha256) = match (answer.as_ref(), writing.end()) {
        // What the disk says comes before what the helper says of a caller that left.
        (_, Err(Some(error))) => return Err(error.into()),
        (Ok(_), Ok(written)) => written,
        _ => return Err(answer.map_or_else(failed, |_| incomplete(OWN_PART))),
    };
    let instant = answer.ok().and_then(|answer| BackupInstant::read(&answer.instant?));
    let instant = instant.ok_or_else(|| incomplete(OWN_PART))?;
    let mut reading = Reading::new(disk.reader(&unfinished()?)?.ok_or(DiskError::Missing)?);
    let checked = ask(
        doors.helper.as_ref(),
        task,
        &Ask::Check { recovery: None },
        &mut reading,
    )
    .map_err(failed)?;
    if checked.instant != Some(instant.written()) {
        return Err(incomplete(OWN_PART));
    }
    *making.made.lock().unwrap_or_else(PoisonError::into_inner) = Some(KeptBackup {
        instant,
        folder: folder.path,
        bytes,
        sha256,
        outcome: Ended::Good,
        code: None,
    });
    Ok(())
}

fn forget_file(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    making.forget_unfinished()
}

/// Empty the exchange folders, now that their copies are in the backup.
fn clear(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let item = OWN_PART;
    making.doors.ask_for(task, &Ask::Clear {}, item).map(drop)
}

/// Whether `disk` has the file of `backup` with the content that the list says.
fn is_whole(disk: &dyn Disk, backup: &KeptBackup) -> Result<bool, Failure> {
    let content = disk.reader(&backup.file()?)?;
    let digest = content.map(|mut content| FileDigest::of(content.as_mut()));
    let digest = digest.transpose().map_err(|_| FAILED)?;
    Ok(digest.is_some_and(|digest| digest.to_hex() == backup.sha256))
}

/// Write in the list that `backup` is there, and that it ended so.
fn put_in_list(making: &Making, backup: &KeptBackup, outcome: Ended) -> Result<(), DiskError> {
    let is_good = outcome == Ended::Good;
    let entry = KeptBackup {
        outcome,
        code: (!is_good).then(|| Code::BackupIncomplete.as_str().to_owned()),
        ..backup.clone()
    };
    making.doors.kept.change(|kept| {
        let is_it = |known: &KeptBackup| known.instant == entry.instant && known.folder == entry.folder;
        match kept.backups.iter_mut().find(|known| is_it(known)) {
            Some(known) => *known = entry,
            None => kept.backups.push(entry),
        }
    })
}

/// Give the backup its name. The list has it before that as one that failed, and as a good one only after it: a cut at any
/// point leaves no file that the list does not name, nor a good backup without its file.
fn keep(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    let (_, disk) = making.doors.folder()?;
    let unfinished = unfinished()?;
    let backup = match making.made() {
        Some(made) => {
            put_in_list(making, &made, Ended::Failed)?;
            disk.rename(&unfinished, &made.file()?)?;
            made
        }
        // After a cut: once it has its name, it is the last one of the list, and was checked before.
        None => {
            let known = making.doors.kept.now();
            let last = known.here().next_back().cloned().ok_or(FAILED)?;
            let has_no_name = disk.files()?.iter().any(|(name, _)| *name == unfinished);
            let is_it = !has_no_name && is_whole(disk.as_ref(), &last)?;
            is_it.then_some(last).ok_or(FAILED)?
        }
    };
    Ok(put_in_list(making, &backup, Ended::Good)?)
}

/// Take away the backup that got its name. When its disk is not there any more, the list keeps it as one that failed, and
/// the next good one deletes it.
fn forget(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    let Some(made) = making.made() else { return Ok(()) };
    let deleted = making.doors.folder().and_then(|(_, disk)| delete(disk.as_ref(), &made));
    if deleted.is_err() {
        return Ok(put_in_list(making, &made, Ended::Failed)?);
    }
    let is_it = |known: &KeptBackup| known.instant == made.instant && known.folder == made.folder;
    Ok(making
        .doors
        .kept
        .change(|kept| kept.backups.retain(|known| !is_it(known)))?)
}

/// Delete the old backups (BKP-1.1): only what the list names and has the content that it says (BKP-1.9). One that cannot
/// be deleted now stays in the list, for the next time. It is no step of the task: once one is deleted, the new one is not
/// undone any more.
pub(super) fn delete_old(doors: &BackupDoors, keep: Kept) {
    let Ok((folder, disk)) = doors.folder() else {
        return;
    };
    let kept = doors.kept.now();
    let old = to_delete(&kept.to_decide(), keep, &doors.zone.zone());
    let gone = |backup: &&KeptBackup| old.contains(&backup.instant) && delete(disk.as_ref(), backup).is_ok();
    let gone: Vec<BackupInstant> = kept.here().filter(gone).map(|backup| backup.instant).collect();
    let is_gone = |path: &PathBuf, instant| *path == folder.path && gone.contains(&instant);
    // On a full disk the list still names files that are gone, which is no failure at the next time.
    let _kept = doors
        .kept
        .change(|kept| kept.backups.retain(|backup| !is_gone(&backup.folder, backup.instant)));
}

/// Delete the file of `backup` from `disk`; one with another content is of somebody else, and stays.
fn delete(disk: &dyn Disk, backup: &KeptBackup) -> Result<(), Failure> {
    if is_whole(disk, backup)? {
        disk.remove(&backup.file()?)?;
    }
    Ok(())
}

/// The steps of the backup `making`, and the position of the first one that a cut does not undo.
pub(super) fn steps(making: &Arc<Making>) -> (Vec<Box<dyn Step>>, usize) {
    let step = |identifier, apply, undo| Named {
        identifier,
        making: making.clone(),
        is_pausing: false,
        check: nothing_to_check,
        apply,
        undo,
    };
    let steps = [
        Named {
            is_pausing: true,
            check: check_folder,
            ..step("pause", pause, nothing_to_undo)
        },
        Named {
            is_pausing: true,
            ..step("copy", copy, forget_copies)
        },
        step("write", write, forget_file),
        step("clear", clear, nothing_to_undo),
        step("keep", keep, forget),
    ];
    let first = steps
        .iter()
        .position(|step| step.identifier == "keep")
        .unwrap_or(steps.len());
    (
        steps.into_iter().map(|step| Box::new(step) as Box<dyn Step>).collect(),
        first,
    )
}

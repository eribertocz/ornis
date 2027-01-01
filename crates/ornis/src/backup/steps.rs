//! The steps of a backup (BKP-1): each brings the same end whatever an interruption left.

use super::call::{Ask, ask};
use super::doors::{BackupDoors, FAILED, OWN_PART, failure_of, incomplete};
use super::keeping::{forget, keep};
use super::kept::{Ended, KeptBackup, Kind};
use super::plan::{How, Plan};
use super::stream::{Reading, Writing};
use crate::updater_call::Action;
use ornis_backup::{BackupInstant, PROVIDER};
use ornis_durable::{DiskError, FileName};
use ornis_module::Owner;
use ornis_random::TaskIdentifier;
use ornis_release_files::Sha256;
use ornis_release_sheet::BackupWhile;
use ornis_task::{Context, Failure, ServiceName, Step};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The name of a backup until it is good: it is of nobody else, because the folder is the one that was chosen.
pub const UNFINISHED: &str = "ornis-backup.unfinished";

pub(super) fn unfinished() -> Result<FileName, DiskError> {
    FileName::new(UNFINISHED).ok_or(DiskError::Refused)
}

/// What the steps of one backup share.
pub(crate) struct Making {
    pub doors: BackupDoors,
    pub plan: Plan,
    /// What is made.
    pub kind: Kind,
    /// The parts that a person said that are left out, because nobody can read them (BKP-5.13).
    pub without: Vec<String>,
    /// Whether an undo found the services running again: it holds them, and stops none.
    pub gave_back: AtomicBool,
    /// The backup that was written and checked, until `keep` keeps it.
    pub made: Mutex<Option<KeptBackup>>,
}

impl Making {
    /// The backup that this run wrote.
    pub fn made(&self) -> Option<KeptBackup> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The names by which the services of the plan are held.
    fn held(&self) -> Vec<ServiceName> {
        let services = self.plan.services.iter();
        services
            .filter_map(|service| ServiceName::new(&service.module))
            .collect()
    }

    pub(crate) fn forget_unfinished(&self) -> Result<(), Failure> {
        // A disk that is no longer there keeps what it has until the next backup.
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
    /// Whether what the pause stopped starts with it.
    pub is_the_end_of_the_pause: bool,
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

    fn gives_services_back(&self) -> bool {
        self.is_the_end_of_the_pause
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

/// Before the first step that holds a service.
fn remember(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    let ran = making.doors.running(&making.plan.services);
    Ok(making.doors.remember(&ran)?)
}

pub(crate) fn pause(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    making.doors.stopped.begin(making.doors.monotonic.elapsed());
    making.doors.pause(task, &making.plan.services)
}

/// Let each module, and the provider while it is on, put its state in its exchange folder.
pub(crate) fn copy(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let doors = &making.doors;
    let empty = |name: &str| {
        let module = name.to_owned();
        doors.ask_for(task, &Ask::Empty { module }, name).map(drop)
    };
    let has_provider = doors.office.layout().provider_settings().exists();
    if has_provider && !making.without.iter().any(|without| without == PROVIDER) {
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
                let ran = doors.run(task, &module.owner.command("backup"));
                if let Some(service) = opened {
                    // Also when its command failed: nobody else stops one that a person had stopped.
                    close(making, task, service)?;
                }
                ran?;
            }
        }
    }
    Ok(())
}

/// Let each module verify what it left (BKP-1.6), while the services run again.
pub(crate) fn verify(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let mut modules = making.plan.modules.iter();
    modules.try_for_each(|module| making.doors.run(task, &module.owner.command("verify_backup")))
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

/// Stop what a failure or a cut left running, and empty the exchange folders. What the pause gave back already goes on.
pub(crate) fn forget_copies(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let doors = &making.doors;
    let manager = &doors.office.services.manager;
    let provider = [Owner::Provider.command("export")];
    let paused = doors.kept.now().paused;
    let gave_back = making.gave_back.load(Ordering::SeqCst);
    let still_paused = making.plan.services.iter().rev().filter(|_| !gave_back);
    let still_paused = still_paused.filter(|service| paused.contains(&service.module));
    let services = still_paused.map(|service| service.hosted.service.clone());
    for service in making.plan.commands().into_iter().chain(provider).chain(services) {
        if !manager.has_ended(&service).unwrap_or(true) {
            doors.act(task, &service, Action::Stop).map_err(|_| FAILED)?;
        }
    }
    if making.plan.pauses() {
        doors.permit(task, Vec::new()).map_err(|_| FAILED)?;
    }
    doors.clear_copies(task);
    Ok(())
}

/// Start what the pause stopped: each module left its copy, and nothing more is needed of it (BKP-1.4). One that does not
/// start is asked for again later, and stops no backup.
fn resume(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    making.doors.start_paused();
    making.doors.stopped.end(making.doors.monotonic.elapsed());
    Ok(())
}

/// The services run by now, and the undo of the step before holds them again: a cut that starts the computer again would leave
/// them stopped.
fn remember_again(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    making.gave_back.store(true, Ordering::SeqCst);
    remember(making, task)
}

/// Write what the helper gives, and let it read it again and check every checksum (BKP-1.6).
pub(crate) fn write(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    let doors = &making.doors;
    let (folder, disk) = doors.folder()?;
    let failed = |error| failure_of(error, OWN_PART);
    doors.copy_record()?;
    let mut writing = Writing::new(doors.volumes.create(&folder.path, &unfinished()?)?);
    let without = making.without.clone();
    let answer = ask(doors.helper.as_ref(), task, &Ask::Backup { without }, &mut writing);
    let (bytes, sha256) = match (answer.as_ref(), writing.end()) {
        // What the disk says comes before what the helper says of a caller that left.
        (_, Err(Some(error))) => return Err(error.into()),
        (Ok(_), Ok(written)) => written,
        _ => return Err(answer.map_or_else(failed, |_| incomplete(OWN_PART))),
    };
    let answer = answer.map_err(failed)?;
    let instant = answer.instant.as_deref().and_then(BackupInstant::read);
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
        check_code: answer.fingerprint,
        kind: making.kind,
        recovery: answer
            .recipient
            .map(|recipient| Sha256::of(recipient.as_bytes()).to_hex()),
    });
    Ok(())
}

fn forget_file(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    making.forget_unfinished()
}

/// Empty the exchange folders, now that their copies are in the backup. One that stays does not undo it.
fn clear(making: &Making, task: TaskIdentifier) -> Result<(), Failure> {
    making.doors.clear_copies(task);
    Ok(())
}

/// The steps of the backup `making`, and the position of the first one that a cut does not undo.
pub(super) fn steps(making: &Arc<Making>) -> (Vec<Box<dyn Step>>, usize) {
    let step = |identifier, apply, undo| Named {
        identifier,
        making: making.clone(),
        is_pausing: false,
        is_the_end_of_the_pause: false,
        check: nothing_to_check,
        apply,
        undo,
    };
    let steps = [
        Named {
            check: check_folder,
            ..step("remember", remember, nothing_to_undo)
        },
        Named {
            is_pausing: true,
            ..step("pause", pause, nothing_to_undo)
        },
        Named {
            is_pausing: true,
            ..step("copy", copy, forget_copies)
        },
        Named {
            is_the_end_of_the_pause: true,
            ..step("resume", resume, remember_again)
        },
        // What it leaves running at a cut, the undo of `copy` stops.
        step("verify", verify, nothing_to_undo),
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

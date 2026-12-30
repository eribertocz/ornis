//! The steps of a restore, in the order of BKP-5.7. After a cut each goes on where it was; before the services open, one that
//! fails brings back what was before.

use super::doors::failed;
use super::putting::Restoring;
use crate::backup::{Ask, HelperError};
use crate::updater_call::{Operation, ask_with};
use ornis_local_call::{MESSAGE_LIMIT, Pieces};
use ornis_random::TaskIdentifier;
use ornis_record::{Action, NewEntry};
use ornis_task::{Context, Failure, Parameters, ServiceName, Step};
use std::io::ErrorKind;
use std::sync::{Arc, PoisonError};

type Act = fn(&Restoring, TaskIdentifier) -> Result<(), Failure>;

/// A step whose parts are functions: what each does is beside its name.
pub(super) struct Named {
    pub identifier: &'static str,
    pub restoring: Arc<Restoring>,
    /// Whether it touches the services, which are held.
    pub holds: bool,
    /// Whether the services open with it: from there on the restore is only finished.
    pub opens: bool,
    pub check: fn(&Restoring, TaskIdentifier) -> Vec<Failure>,
    pub apply: Act,
    pub undo: Act,
    pub learned: fn(&Restoring) -> Parameters,
}

impl Step for Named {
    fn identifier(&self) -> &'static str {
        self.identifier
    }

    fn services(&self) -> Vec<ServiceName> {
        let services = if self.holds {
            self.restoring.doors.services()
        } else {
            Ok(Vec::new())
        };
        let services = services.unwrap_or_default().into_iter();
        services
            .filter_map(|service| ServiceName::new(&service.module))
            .collect()
    }

    fn gives_services_back(&self) -> bool {
        self.opens
    }

    fn is_only_finished(&self) -> bool {
        self.opens
    }

    fn waits_for_a_person(&self, _: &Context<'_>) -> bool {
        self.restoring.waits.now().is_some()
    }

    fn check(&self, context: &Context<'_>) -> Vec<Failure> {
        (self.check)(&self.restoring, context.task())
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.apply)(&self.restoring, context.task())
    }

    /// Each part proves by itself what it did before it says that it is done.
    fn verify(&self, _: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }

    fn learned(&self) -> Parameters {
        (self.learned)(&self.restoring)
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.undo)(&self.restoring, context.task())
    }
}

fn nothing_to_check(_: &Restoring, _: TaskIdentifier) -> Vec<Failure> {
    Vec::new()
}

fn nothing_to_undo(_: &Restoring, _: TaskIdentifier) -> Result<(), Failure> {
    Ok(())
}

/// The file, its key and who signed it, and the folder of the archive, before anything changes.
fn check_everything(restoring: &Restoring, task: TaskIdentifier) -> Vec<Failure> {
    let is_over = restoring.before.is_over;
    let folder = is_over.then(|| restoring.doors.backups.folder().err()).flatten();
    // The way back goes to the address that it says.
    let configuration = is_over.then(|| restoring.doors.configuration().err()).flatten();
    let found = restoring.found(task).err();
    folder.into_iter().chain(configuration).chain(found).collect()
}

/// Let the helper go on alone after a cut, and say in the record and outside of the computer what was asked (BKP-5.2).
fn request(restoring: &Restoring, task: TaskIdentifier) -> Result<(), Failure> {
    let doors = &restoring.doors;
    if restoring.before.is_over {
        // The next step holds them.
        doors.backups.remember(&restoring.before.ran)?;
    }
    doors.ask(task, &Ask::BeginRestore {})?;
    let mut record = restoring.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
    let last = record.read(record.head().0, 1).map_err(|error| error.0)?;
    let is_said = |entry: &ornis_record::Entry| entry.task == task && entry.action.known() == Some(Action::Restore);
    if !last.iter().any(is_said) {
        let entry = NewEntry {
            actor: restoring.actor.clone(),
            action: Action::Restore,
            target: restoring.target(),
            task,
        };
        let written = record.append(restoring.engine.clock.as_ref(), entry);
        written.map_err(|error| error.0)?;
    }
    drop(record);
    // Without an answer of it the restore goes on, and the copy is tried again when the program follows it (BKP-4.7).
    if let Ok(configuration) = doors.configuration() {
        (doors.copy_outside)(&configuration);
    }
    Ok(())
}

fn end_request(restoring: &Restoring, task: TaskIdentifier) -> Result<(), Failure> {
    restoring.waits.clear();
    restoring.doors.ask(task, &Ask::UndoRestore {})
}

/// The manifest goes to the updater.
struct Manifest<'manifest>(&'manifest [u8]);

impl Pieces for Manifest<'_> {
    fn take(&mut self, _: &[u8]) -> std::io::Result<()> {
        Err(ErrorKind::InvalidData.into())
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        let (piece, rest) = self.0.split_at(self.0.len().min(MESSAGE_LIMIT));
        self.0 = rest;
        Ok(piece.to_vec())
    }
}

/// Let the updater verify by itself that this backup may be restored over the installed row (PRC-5.2, operation 3).
fn row(restoring: &Restoring, task: TaskIdentifier) -> Result<(), Failure> {
    let found = restoring.found(task)?;
    let operation = Operation::RestoreRow {
        signer: found.signer.clone(),
        signature: found.signature.clone(),
        fingerprint: found.check_code.clone(),
    };
    let updater = restoring.doors.backups.office.updater.as_ref();
    let accepted = ask_with(updater, task, &operation, &mut Manifest(&found.manifest));
    // The helper compared the row already, and says it with its text: here only another program may differ.
    accepted.map(drop).map_err(failed)
}

/// Start every module for `ornis` only, and stop it again once it answers that it is ready.
fn try_services(restoring: &Restoring, task: TaskIdentifier) -> Result<(), Failure> {
    for service in &restoring.doors.services()? {
        restoring.doors.backups.open(task, &service.module, &service.hosted)?;
    }
    stop_trying(restoring, task)
}

fn stop_trying(restoring: &Restoring, task: TaskIdentifier) -> Result<(), Failure> {
    for service in restoring.doors.services()?.iter().rev() {
        restoring.doors.stop(task, &service.hosted.service)?;
    }
    restoring.doors.end_permission(task)
}

/// Everybody reaches the installation again, and what was before it goes.
fn open(restoring: &Restoring, task: TaskIdentifier) -> Result<(), Failure> {
    // What the modules have of an archived state is no longer needed: from here on nothing comes back.
    restoring.doors.ask(task, &Ask::SettleRestore {})?;
    restoring.open_provider(task)?;
    restoring.doors.end_permission(task)
}

/// The failure of a restore because of `item`, when the helper names nothing.
pub(super) fn incomplete_of(error: HelperError, item: &str) -> Failure {
    crate::backup::failure_of(error, item)
}

/// The steps, in their order.
pub(super) fn steps(restoring: &Arc<Restoring>) -> Vec<Box<dyn Step>> {
    let step = |identifier, apply: Act, undo: Act| Named {
        identifier,
        restoring: restoring.clone(),
        holds: true,
        opens: false,
        check: nothing_to_check,
        apply,
        undo,
        learned: |_| Parameters::new(),
    };
    let steps = [
        Named {
            holds: false,
            check: check_everything,
            ..step("request", request, end_request)
        },
        step("row", row, nothing_to_undo),
        step("archive", Restoring::archive, Restoring::forget_archive),
        step("state", Restoring::put, Restoring::bring_back),
        step("address", Restoring::prepare_address, nothing_to_undo),
        Named {
            learned: Restoring::learned,
            ..step("access", Restoring::take_access, nothing_to_undo)
        },
        step("try", try_services, stop_trying),
        Named {
            holds: false,
            opens: true,
            ..step("open", open, nothing_to_undo)
        },
    ];
    steps.into_iter().map(|step| Box::new(step) as Box<dyn Step>).collect()
}

//! Restoring a backup and undoing that (BKP-5): the file, the order, and how the last one ended.

use super::backing::told;
use super::behind::{Behind, Shown};
use super::checked::{refusal_of, written_file};
use super::copies::written_folder;
use super::ended::{Ended, Made};
use super::moment::{clock, moment};
use super::operations::body;
use crate::restore::{Allowed, Found, NotRead, NotRestored, Order, Restored, Source, Told, Typed};
use ornis_access::{ConfirmedAction, Subject};
use ornis_console::{Call, Fresh, Given, Refusal, SessionKey};
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Outcome};
use ornis_task::TaskError;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use zeroize::Zeroizing;

/// `RestoreSource` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileAndSheet {
    folder: PathBuf,
    file: String,
    recovery: Zeroizing<String>,
    check_code: String,
}

/// `RestoreOrder` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoreOrder {
    file: String,
    without: Option<String>,
}

/// `RestoreUndoOrder` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UndoOrder {
    recovery: Option<Zeroizing<String>>,
    check_code: Option<String>,
    without: Option<String>,
}

impl UndoOrder {
    /// What was typed of the sheet, both of them or nothing, and the part that is left out.
    fn read(self) -> Result<(Option<Typed>, Option<String>), Refusal> {
        match (self.recovery, self.check_code) {
            (Some(recovery), Some(check_code)) => Ok((Some(Typed { recovery, check_code }), self.without)),
            (None, None) => Ok((None, self.without)),
            _ => Err(Refusal::malformed()),
        }
    }
}

/// The kinds of a restore and of its undo.
pub(super) const KINDS: [&str; 2] = ["restore", "restore_undo"];

/// Why a restore did not end, as its page says it.
fn not_restored(error: &NotRestored) -> Refusal {
    match error {
        NotRestored::Unconfirmed(_) => Refusal::unconfirmed(),
        NotRestored::File(error) => refusal_of(error),
        NotRestored::Refused(failures) => failures.first().map_or(Refusal::failed(), told),
        NotRestored::Task(TaskError::Undone(failure)) => told(failure),
        NotRestored::Task(TaskError::Refused(failures)) => failures.first().map_or(Refusal::failed(), told),
        NotRestored::Task(_) | NotRestored::Waits(_) => Refusal::failed(),
    }
}

/// What hears the end of the restore `task`: its page, and the memory of what was typed, which is over with a good one.
fn told_to(behind: &Behind, task: TaskIdentifier) -> Told {
    let (tasks, shown) = (behind.tasks.clone(), behind.shown.clone());
    let tell = move |ended: &Result<Restored, NotRestored>| {
        shown.end_restore(ended.is_ok());
        let ended = match ended {
            Ok(_) => Ended::Finished(Made::default()),
            Err(error) => Ended::Failed(Box::new(not_restored(error))),
        };
        tasks.end(task, ended);
    };
    Told::new(task, Box::new(tell))
}

impl Shown {
    /// `session` drives a restore from now on: only it answers what that waits for.
    fn drive(&self, session: SessionKey) {
        self.driving().session = Some(session);
    }

    /// The restore ended; a good one needs the file and its sheet no more.
    fn end_restore(&self, is_good: bool) {
        *self.driving() = Default::default();
        if is_good {
            self.checked.clear();
        }
    }
}

/// `getRestore`.
pub(super) fn read(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let known = (behind.written_undo(), behind.written_outcome());
    Ok(behind.restoring().read(call, known))
}

/// The answers of a restore that waits: while the program follows the installation none does, and there is nothing to answer.
pub(super) fn waits(_: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    if call.operation == "openRestoredAdministrator" {
        return Ok(Given::read(Value::String("/".to_owned())));
    }
    Err(Refusal::absent())
}

/// `getRestoreFiles`.
pub(super) fn files(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let in_use = behind.own_backups()?.doors.kept.now().folder.map(|folder| folder.path);
    let asked = call.query.get("folder").filter(|folder| !folder.is_empty());
    let folder = asked.map(PathBuf::from).or(in_use).ok_or(Refusal::failed())?;
    let mut files = behind.files_of(&folder);
    // By its instant, which the name has: the newest first, and the archives after the backups.
    files.sort_by_key(|(name, _)| {
        let named = crate::backup::named(name.as_str());
        (
            named.map(|(kind, _)| kind != crate::backup::Kind::Backup),
            std::cmp::Reverse(named.map(|(_, instant)| instant)),
        )
    });
    let partial = behind.partial_files(&folder);
    let offered = files.iter().filter(|(name, _)| !partial.contains(name));
    let written = offered.filter_map(|(name, bytes)| written_file((&folder, name.as_str()), *bytes, &zone));
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "folder": written_folder(&folder),
        "path": folder.display().to_string(),
        "files": written.collect::<Vec<_>>(),
    })))
}

/// `checkBackupFile`: it answers at once, and `getRestore` says how far it is.
pub(super) fn check(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let asked: FileAndSheet = body(call)?;
    let (source, bytes) = behind.backup_file(&asked.folder, &asked.file)?;
    if behind.partial_files(&source.folder).contains(&source.file) {
        // A part of it is missing, so it is never restored (BKP-5.13).
        return Err(refusal_of(&NotRead::Damaged));
    }
    let typed = Typed {
        recovery: asked.recovery,
        check_code: asked.check_code,
    };
    let session = (call.session, behind.monotonic.elapsed());
    let checked = &behind.shown.checked;
    checked.begin(behind.restores()?, session, (source, bytes), typed, behind.draw()?)?;
    Ok(Given::default())
}

/// `forgetBackupFile`.
pub(super) fn forget(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    behind.shown.checked.forget(call.session);
    Ok(Given::default())
}

impl Behind {
    /// The partial archives of `folder`: nothing is restored from them, so they are never offered (BKP-5.13).
    fn partial_files(&self, folder: &std::path::Path) -> Vec<ornis_durable::FileName> {
        let kept = self.backups.as_ref().map(|backups| backups.doors.kept.now());
        let all = kept.iter().flat_map(|kept| &kept.backups);
        let partial = all.filter(|known| known.kind == crate::backup::Kind::Partial && known.folder == folder);
        partial.filter_map(|known| known.file().ok()).collect()
    }

    /// What `call` restores: the file that its session gave, once it was read.
    fn checked_for(&self, call: &Call) -> Result<(RestoreOrder, Found, Typed), Refusal> {
        let order: RestoreOrder = body(call)?;
        let checked = self.shown.checked.of(call.session, self.monotonic.elapsed());
        let checked = checked.filter(|checked| checked.source.file.as_str() == order.file);
        let checked = checked.ok_or(Refusal::absent())?;
        let found = checked.found().cloned().ok_or(Refusal::absent())?;
        self.may_go_without(order.without.as_ref())?;
        Ok((order, found, checked.typed))
    }

    /// A part is left out only after a try stopped because of it (BKP-5.13).
    fn may_go_without(&self, part: Option<&String>) -> Result<(), Refusal> {
        let is_known = part.is_none() || part == self.restores()?.unreadable().as_ref();
        is_known.then_some(()).ok_or(Refusal::absent())
    }

    /// The archive that undoes the last restore, and whether its sheet is asked.
    fn undone_by(&self) -> Result<(Source, bool), Refusal> {
        let (archive, source) = self.restores()?.offered().ok_or(Refusal::absent())?;
        let needs_sheet = self.needs_sheet(archive.check_code.as_deref());
        Ok((source, needs_sheet))
    }

    /// `RestoreUndo` of the document.
    pub(super) fn written_undo(&self) -> Option<Value> {
        let (archive, source) = self.restores().ok()?.offered()?;
        Some(json!({
            "file": source.file.as_str(),
            "at": moment(archive.instant.time(), &self.doors.zone.zone()),
            // Only its own row restores an archive (BKP-5.3).
            "version": env!("CARGO_PKG_VERSION"),
            "needs_sheet": self.needs_sheet(archive.check_code.as_deref()),
            "minutes": null,
        }))
    }

    /// `RestoreOutcome` of the document: how the last one ended, when it ended well since this program started.
    pub(super) fn written_outcome(&self) -> Option<Value> {
        let restores = self.restores().ok()?;
        let restored = restores.last()?.ok()?;
        let is_it = |entry: &&ornis_record::Entry| {
            let outcome = entry.target.known.outcome();
            entry.action.known() == Some(Action::Restore) && matches!(outcome, Some(Outcome::Done | Outcome::Finished))
        };
        let entries = self.entries();
        let task = entries.iter().rev().find(is_it)?.task.to_string();
        let people = self.entrance.people().map(|service| service.people());
        let name = |subject: &Subject| {
            let known = people.as_ref().and_then(|people| people.person(subject));
            known.map_or_else(|| subject.to_string(), |person| person.name.clone())
        };
        let archive = restores.offered().map(|(_, source)| source.file.as_str().to_owned());
        Some(json!({
            "task": task,
            "at": moment(restored.since.time(), &self.doors.zone.zone()),
            "address": self.facts.dashboards,
            "not_given": restored.not_given.iter().map(name).collect::<Vec<_>>(),
            "from_backup": restored.from_backup,
            "partial": restored.partial_archive.is_some(),
            "archive": restored.partial_archive.or(archive),
        }))
    }
}

/// Whether `startRestore` is confirmed: always, for the file that was read.
pub(super) fn confirms(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    behind.checked_for(call).map(|_| true)
}

/// `startRestore`: the program ends what follows the installation, restores, and reads everything again.
pub(super) fn start(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    let (order, found, typed) = behind.checked_for(call)?;
    // Held until the task is marked as begun: two orders of one instant never begin both (ADM-7.1).
    let alone = behind.alone()?;
    let authorized = behind
        .entrance
        .authorize(ConfirmedAction::Restore, &call.person, fresh)?;
    let task = behind.draw()?;
    behind.tasks.begin((task, KINDS[0]), Behind::actor(&call.person), None);
    drop(alone);
    behind.shown.drive(call.session);
    behind.assistance.restores.order(Order {
        told: Some(told_to(behind, task)),
        allowed: Allowed::Confirmed(authorized),
        found,
        typed: Some(typed),
        without: order.without.into_iter().collect(),
    });
    behind.begun(task, call)
}

/// Whether `undoRestore` is confirmed: always, with the sheet when it is needed.
pub(super) fn confirms_undo(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let (source, needs_sheet) = behind.undone_by()?;
    let (typed, without) = body::<UndoOrder>(call)?.read()?;
    behind.may_go_without(without.as_ref())?;
    behind.shown.means(call, &source);
    (typed.is_some() || !needs_sheet)
        .then_some(true)
        .ok_or(Refusal::malformed())
}

/// `undoRestore`: the archive is read whole first, while everything goes on.
pub(super) fn undo(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    let (source, _) = behind.undone_by()?;
    behind.shown.is_meant(call, &source)?;
    let ((typed, without), restores) = (body::<UndoOrder>(call)?.read()?, behind.restores()?);
    behind.may_go_without(without.as_ref())?;
    // Held until the task is marked as begun: two orders of one instant never begin both (ADM-7.1).
    let alone = behind.alone()?;
    let authorized = behind
        .entrance
        .authorize(ConfirmedAction::Restore, &call.person, fresh)?;
    let task = behind.draw()?;
    behind.tasks.begin((task, KINDS[1]), Behind::actor(&call.person), None);
    drop(alone);
    behind.shown.drive(call.session);
    let (told, desk) = (told_to(behind, task), behind.assistance.restores.clone());
    let read = move || match restores.look(&source, typed.as_ref()) {
        Ok(found) => desk.order(Order {
            told: Some(told),
            allowed: Allowed::Confirmed(authorized),
            found,
            typed,
            without: without.into_iter().collect(),
        }),
        Err(error) => told.end(&Err(NotRestored::File(error))),
    };
    behind.in_a_thread(task, "read-archive", read)?;
    behind.begun(task, call)
}

/// Whether `deleteArchive` is confirmed: always, when there is one.
pub(super) fn confirms_deletion(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let (_, archive) = behind.restores()?.offered().ok_or(Refusal::absent())?;
    behind.shown.means(call, &archive);
    Ok(true)
}

/// `deleteArchive`.
pub(super) fn delete(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    let restores = behind.restores()?;
    let (_, archive) = restores.offered().ok_or(Refusal::absent())?;
    behind.shown.is_meant(call, &archive)?;
    let _alone = behind.alone()?;
    let authorized = behind
        .entrance
        .authorize(ConfirmedAction::DeleteArchive, &call.person, fresh)?;
    let deleted = restores.delete_archive(authorized, &archive);
    deleted.map_err(|_| Refusal::failed())?;
    Ok(Given::default())
}

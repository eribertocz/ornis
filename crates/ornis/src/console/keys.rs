//! The internal keys and the recovery key (SEC-5, BKP-2.11): a key passes through the memory of the console once, and is in no
//! line, file or answer but the one that shows it.

use super::backing::{told, told_of};
use super::behind::Behind;
use super::copies::written_folder;
use super::drawn::digits;
use super::ended::{Ended, Made};
use super::moment::clock;
use super::operations::body;
use super::tasks::engine_of;
use crate::rotation::{Allowed, NewRecoveryKey, NotAllowed, NotRotated, Order, Rotated, Rotations};
use ornis_access::ConfirmedAction;
use ornis_catalog::{ErrorKey, ErrorMessage};

use ornis_console::{Call, Fresh, Given, Refusal, SessionKey, WITHOUT_USE};
use ornis_module::{Layout, Owner, System};
use ornis_task::TaskError;
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use zeroize::Zeroizing;

/// The command that allows a new recovery key on the computer of Ornis (BKP-2.11).
const ALLOW: &str = "allow-new-recovery-key";

/// The new recovery key that waits for its group, and the session that it was given to.
#[derive(Default)]
pub struct NewKey(Mutex<Option<(SessionKey, Duration, NewRecoveryKey)>>);

impl fmt::Debug for NewKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NewKey")
    }
}

impl NewKey {
    fn known(&self) -> MutexGuard<'_, Option<(SessionKey, Duration, NewRecoveryKey)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forget it once it waited at `now` for as long as a session without use, or the session that has it does not last: nobody types
    /// its group any more. Whether it was so. One that is being confirmed stays.
    fn forget_late(&self, now: Duration, lasts: impl Fn(SessionKey) -> bool) -> bool {
        let Ok(mut known) = self.0.try_lock() else { return false };
        let is_late = |(session, since, _): &mut (SessionKey, Duration, NewRecoveryKey)| {
            now.saturating_sub(*since) >= WITHOUT_USE || !lasts(*session)
        };
        known.take_if(is_late).is_some()
    }
}

impl Behind {
    /// Take out of the memory what a person typed or was given and nobody may use any more: its time ended, or its session does not
    /// last.
    pub fn forget_late(&self, lasts: impl Fn(SessionKey) -> bool) {
        let now = self.monotonic.elapsed();
        self.shown.checked.forget_late(now, &lasts);
        if self.new_key.forget_late(now, &lasts)
            && let Ok(rotations) = self.rotations_here()
        {
            rotations.forget_new_recovery_key();
        }
    }
}

/// `KeyRotation` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rotation {
    recovery: Option<Zeroizing<String>>,
    with_root: bool,
}

/// `KeyInUse` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InUse {
    recovery: Option<Zeroizing<String>>,
}

/// `KeptCode` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptCode {
    fingerprint: String,
}

/// `KeyGroup` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    group: Zeroizing<String>,
}

/// The word of the document for the system of the installation.
pub(super) const fn system_of(layout: &Layout) -> &'static str {
    match layout.system() {
        System::Linux => "linux",
        System::Windows => "windows",
    }
}

/// What an administrator of the computer types.
fn command(layout: &Layout) -> String {
    match layout.system() {
        System::Linux => format!("sudo ornis {ALLOW}"),
        System::Windows => {
            let program = layout.program(Owner::Ornis, "ornis");
            format!("\"{}\" {ALLOW}", program.display())
        }
    }
}

/// `error`, which a person corrects in the same page.
fn conflict(error: &ErrorMessage) -> Refusal {
    Refusal {
        status: 409,
        ..told_of(error)
    }
}

impl Behind {
    fn rotations_here(&self) -> Result<&Rotations, Refusal> {
        self.assistance.rotations.as_ref().ok_or(Refusal::failed())
    }

    /// Why a rotation did not end.
    fn not_rotated(&self, error: &NotRotated) -> Refusal {
        match error {
            NotRotated::Unconfirmed => Refusal::unconfirmed(),
            NotRotated::NotReady => Refusal::failed(),
            NotRotated::WrongGroup(error) => conflict(error),
            NotRotated::Refused(failures) => failures.first().map_or(Refusal::failed(), told),
            NotRotated::Task(TaskError::Busy(_) | TaskError::Held) => self.busy(),
            NotRotated::Task(TaskError::Undone(failure)) => told(failure),
            NotRotated::Task(_) => Refusal::failed(),
        }
    }

    /// Tell the notices what `rotated` changes of them.
    fn tell_rotated(&self, rotated: &Rotated) {
        rotated
            .changes
            .iter()
            .cloned()
            .for_each(|change| self.desk.tell(change));
    }
}

/// `getKeys`.
pub(super) fn read(behind: &Arc<Behind>, _: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let rotations = behind.rotations_here()?;
    let new_code = behind.check_codes()?.1;
    let layout = behind.office.layout();
    let (system, command) = (system_of(layout), command(layout));
    // What the console never changes is left for a person after every rotation (SEC-5.4).
    let domain = rotations.is_public.then_some("domain");
    let company = rotations.provider.is_none().then_some("company");
    let still: Vec<&str> = domain
        .into_iter()
        .chain(company)
        .filter(|_| new_code.is_some())
        .collect();
    let has_authority = rotations.has_own_authority();
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "needs_sheet": has_authority,
        "minutes": null,
        "new_code": new_code,
        "still": still,
        "lost": {
            "system": system,
            "command": command,
            "allowed": rotations.is_new_key_allowed(),
            "new_authority": has_authority,
        },
    })))
}

/// Whether `rotateKeys` is confirmed: always, once it has the key that it needs.
pub(super) fn confirms_rotation(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let asked: Rotation = body(call)?;
    let needs_one = behind.rotations_here()?.has_own_authority();
    (!needs_one || asked.recovery.is_some())
        .then_some(true)
        .ok_or(Refusal::malformed())
}

/// `rotateKeys`.
pub(super) fn rotate(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    let (asked, rotations): (Rotation, _) = (body(call)?, behind.rotations_here()?.clone());
    // Held until the task is marked as begun: two orders of one instant never begin both (ADM-7.1).
    let alone = behind.alone()?;
    let action = ConfirmedAction::RotateKeys;
    let authorized = behind.entrance.authorize(action, &call.person, fresh)?;
    let task = behind.draw()?;
    behind.tasks.begin((task, "keys"), Behind::actor(&call.person), None);
    drop(alone);
    let own = behind.clone();
    let order = Order {
        recovery: asked.recovery,
        with_root: asked.with_root,
        permission: None,
    };
    let work = move || {
        let engine = engine_of(&own.engine, task);
        let ended = match rotations.rotate((&engine, own.assistance.all.as_ref()), authorized, order) {
            Ok(rotated) => {
                own.tell_rotated(&rotated);
                Ended::Finished(Made::default())
            }
            Err(NotRotated::Task(TaskError::Busy(_) | TaskError::Held)) => {
                Ended::Failed(Box::new(own.busy_beside(task)))
            }
            Err(error) => Ended::Failed(Box::new(own.not_rotated(&error))),
        };
        own.tasks.end(task, ended);
    };
    behind.in_a_thread(task, "rotation", work)?;
    behind.begun(task, call)
}

/// `keepCheckCode`.
pub(super) fn keep_code(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let code: KeptCode = body(call)?;
    let changes = behind.rotations_here()?.keep_check_code(&digits(&code.fingerprint));
    // Another code than the one that waits is that of a page of before.
    let changes = changes.ok_or(Refusal::absent())?;
    changes.into_iter().for_each(|change| behind.desk.tell(change));
    Ok(Given::default())
}

/// Whether `makeRecoveryKey` is confirmed: always.
pub(super) fn confirms_new_key(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    body::<InUse>(call)?;
    behind.rotations_here().map(|_| true)
}

/// `NewRecoveryKey` of the document.
fn written(behind: &Behind, new: &NewRecoveryKey) -> Result<Value, Refusal> {
    Ok(json!({
        "groups": new.groups.groups().collect::<Vec<_>>(),
        "asked": new.asked,
        "check_code": behind.check_codes()?.0,
    }))
}

/// `makeRecoveryKey`: it is shown once, to the session that confirmed it.
pub(super) fn make(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let fresh = fresh.ok_or(Refusal::unconfirmed())?;
    let in_use: InUse = body(call)?;
    let action = ConfirmedAction::RotateKeys;
    let authorized = behind.entrance.authorize(action, &call.person, fresh)?;
    // Not while a task puts another one in force.
    let _alone = behind.alone()?;
    let allowed = in_use.recovery.map_or(Allowed::ByAdministrator, Allowed::ByKey);
    let new = behind.rotations_here()?.new_recovery_key(authorized, allowed);
    let new = new.map_err(|error| match error {
        NotAllowed::Unconfirmed => Refusal::unconfirmed(),
        NotAllowed::WrongKey(error) => conflict(&error),
        NotAllowed::NotNow => Refusal::new(409).with_text(ErrorKey::RECOVERY_KEY_NOT_ALLOWED.identifier()),
        NotAllowed::Failed => Refusal::failed(),
    })?;
    let answer = written(behind, &new).inspect_err(|_| {
        // Nobody has its groups.
        if let Ok(rotations) = behind.rotations_here() {
            rotations.forget_new_recovery_key();
        }
    })?;
    *behind.new_key.known() = Some((call.session, behind.monotonic.elapsed(), new));
    Ok(Given {
        once: Some("recovery_key"),
        ..Given::read(answer)
    })
}

/// `forgetRecoveryKey`: another session's is not touched.
pub(super) fn forget(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let mut known = behind.new_key.known();
    known
        .take_if(|(session, ..)| *session == call.session)
        .ok_or(Refusal::absent())?;
    behind.rotations_here()?.forget_new_recovery_key();
    Ok(Given::default())
}

/// `confirmRecoveryKey`: with another group nothing changes, and it may be typed again.
pub(super) fn confirm(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let typed: Group = body(call)?;
    let (mut known, now) = (behind.new_key.known(), behind.monotonic.elapsed());
    let is_own = |(session, since, _): &&(SessionKey, Duration, NewRecoveryKey)| {
        *session == call.session && now.saturating_sub(*since) < WITHOUT_USE
    };
    let new = known.as_ref().filter(is_own);
    let (_, _, new) = new.ok_or(Refusal::absent())?;
    let engine = (
        &behind.engine,
        behind.assistance.all.as_ref() as &dyn ornis_task::Assistants,
    );
    let confirmed = behind.rotations_here()?.confirm_recovery_key(engine, new, &typed.group);
    let is_kept = matches!(
        confirmed,
        Err(NotRotated::WrongGroup(_) | NotRotated::Task(TaskError::Busy(_) | TaskError::Held))
    );
    if !is_kept {
        // In force, or forgotten by the task that was undone: nobody needs it here any more.
        *known = None;
    }
    drop(known);
    let rotated = confirmed.map_err(|error| behind.not_rotated(&error))?;
    behind.tell_rotated(&rotated);
    let folders = rotated.earlier_folders.iter().map(|folder| written_folder(folder));
    Ok(Given::read(json!({ "earlier_folders": folders.collect::<Vec<_>>() })))
}

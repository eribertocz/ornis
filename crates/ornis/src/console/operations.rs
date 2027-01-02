//! Every operation that the program does, in one list. The console has already checked the session, the permission, the origin,
//! the identifier of the order and the fresh sign-in when one of these is called: a new one is one line here and its function,
//! and never a check of any of them.

use super::behind::Behind;
use super::{
    address, backing, copies, home, invitations, keys, names, notices, own_passkeys, people, recorded, report,
    restoring, seals, starting, stopping, versions,
};
use ornis_console::{Call, Fresh, Given, Refusal};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;

/// Does one operation. Who asks for one that needs a fresh sign-in comes with it.
type Does = fn(&Arc<Behind>, &Call, Option<&Fresh>) -> Result<Given, Refusal>;

/// Whether this call of one that may need a fresh sign-in needs it. What is refused whoever confirms it is refused here, so that
/// nobody signs in again for nothing.
type Confirms = fn(&Arc<Behind>, &Call) -> Result<bool, Refusal>;

/// Those that only read, and those that no person confirms.
const DONE: [(&str, Does); 38] = [
    ("getInstallation", home::installation),
    ("answerNotice", notices::answer),
    ("reopenNotice", notices::reopen),
    ("getServices", home::services),
    ("startService", starting::start),
    ("startBackup", backing::start),
    ("getRecord", recorded::page),
    ("reviewRecord", recorded::review),
    ("getVersions", versions::versions),
    ("getDiagnosticReport", report::report),
    ("getBackups", copies::read),
    ("getBackupSettings", copies::settings),
    ("countDeletedBackups", copies::count),
    ("getSeals", seals::read),
    ("getAddress", address::read),
    ("getNames", names::read),
    ("showNames", names::show),
    ("getPeople", people::read),
    ("reviewAdministrators", people::review),
    ("invitePerson", invitations::invite),
    ("cancelInvitation", invitations::cancel),
    ("getLinkState", invitations::state),
    ("getOwnPasskeys", own_passkeys::read),
    ("openOwnPasskey", own_passkeys::open),
    ("getKeys", keys::read),
    ("keepCheckCode", keys::keep_code),
    ("forgetRecoveryKey", keys::forget),
    ("confirmRecoveryKey", keys::confirm),
    ("getRestore", restoring::read),
    ("getRestoreFiles", restoring::files),
    ("checkBackupFile", restoring::check),
    ("forgetBackupFile", restoring::forget),
    ("confirmRestoredPeople", restoring::waits),
    ("nameRestoredAdministrator", restoring::waits),
    ("createRestoredAdministrator", restoring::waits),
    ("openRestoredAdministrator", restoring::waits),
    ("pauseOrnis", stopping::pause),
    ("resumeOrnis", stopping::resume),
];

/// Those that a person confirms with a fresh sign-in, always or in some cases.
const CONFIRMED: [(&str, Does, Confirms); 17] = [
    ("openToDevices", address::open, address::can_open),
    ("uninstall", backing::uninstall, backing::confirms_uninstall),
    ("inviteAgain", invitations::again, invitations::confirms_again),
    (
        "giveRegistrationLink",
        invitations::register_again,
        invitations::confirms_registration,
    ),
    ("changeRole", people::change_role, people::confirms_role),
    ("confirmAdministrator", people::confirm, people::confirms_confirmation),
    ("deactivatePerson", people::deactivate, people::is_of_administrator),
    ("activatePerson", people::activate, people::is_of_administrator),
    ("removePerson", people::remove, people::is_of_administrator),
    ("removePasskey", people::remove_passkey, people::is_of_administrator),
    ("changeBackupSettings", copies::change, copies::confirms),
    ("chooseSeals", seals::choose, seals::confirms),
    ("startRestore", restoring::start, restoring::confirms),
    ("undoRestore", restoring::undo, restoring::confirms_undo),
    ("deleteArchive", restoring::delete, restoring::confirms_deletion),
    ("rotateKeys", keys::rotate, keys::confirms_rotation),
    ("makeRecoveryKey", keys::make, keys::confirms_new_key),
];

/// The names of them all.
pub fn done() -> impl Iterator<Item = &'static str> {
    let confirmed = CONFIRMED.iter().map(|(name, ..)| *name);
    DONE.iter().map(|(name, _)| *name).chain(confirmed)
}

/// The body of `call` as `T` writes it; what is not of the document is refused.
pub(super) fn body<T: DeserializeOwned>(call: &Call) -> Result<T, Refusal> {
    // Every body of the document is an object; a list would fill the members of `T` by their order.
    let body = call.body.clone().filter(Value::is_object);
    let body = body.ok_or(Refusal::malformed())?;
    serde_json::from_value(body).map_err(|_| Refusal::malformed())
}

/// Whether `call` waits for a fresh sign-in.
pub(super) fn needs_confirmation(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let found = CONFIRMED.iter().find(|(known, ..)| *known == call.operation);
    found.map_or(Ok(false), |(_, _, confirms)| confirms(behind, call))
}

/// Do `call`. Without the fresh sign-in that it needs it does nothing, whoever calls.
pub(super) fn answer(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    if let Some((_, does)) = DONE.iter().find(|(known, _)| *known == call.operation) {
        return does(behind, call, fresh);
    }
    let found = CONFIRMED.iter().find(|(known, ..)| *known == call.operation);
    let (_, does, confirms) = found.ok_or(Refusal::failed())?;
    if fresh.is_none() && confirms(behind, call)? {
        return Err(Refusal::unconfirmed());
    }
    does(behind, call, fresh)
}

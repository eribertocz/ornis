//! Every operation that the program does, in one list. The console has already checked the session, the permission, the origin,
//! the identifier of the order and the fresh sign-in when one of these is called: a new one is one line here and its function,
//! and never a check of any of them.

use super::behind::Behind;
use super::{backing, home, notices, recorded, report, starting, versions};
use ornis_console::{Call, Fresh, Given, Refusal};
use serde::de::DeserializeOwned;
use std::sync::Arc;

/// Does one operation. Who asks for one that needs a fresh sign-in comes with it.
type Does = fn(&Arc<Behind>, &Call, Option<&Fresh>) -> Result<Given, Refusal>;

/// The operations that reach their door.
const DONE: [(&str, Does); 10] = [
    ("getInstallation", |behind, call, fresh| {
        home::installation(behind, call, fresh)
    }),
    ("answerNotice", |behind, call, fresh| {
        notices::answer(behind, call, fresh)
    }),
    ("reopenNotice", |behind, call, fresh| {
        notices::reopen(behind, call, fresh)
    }),
    ("getServices", |behind, call, fresh| home::services(behind, call, fresh)),
    ("startService", starting::start),
    ("startBackup", |behind, call, fresh| backing::start(behind, call, fresh)),
    ("getRecord", |behind, call, fresh| recorded::page(behind, call, fresh)),
    ("reviewRecord", |behind, call, fresh| {
        recorded::review(behind, call, fresh)
    }),
    ("getVersions", |behind, call, fresh| {
        versions::versions(behind, call, fresh)
    }),
    ("getDiagnosticReport", |behind, call, fresh| {
        report::report(behind, call, fresh)
    }),
];

/// The operations of the document that are left for #410: each answers `503` after its permission was checked, and changes
/// nothing. The list goes with the last of them.
pub const LEFT: [&str; 43] = [
    "getBackups",
    "getAddress",
    "openToDevices",
    "uninstall",
    "getPeople",
    "invitePerson",
    "reviewAdministrators",
    "getLinkState",
    "inviteAgain",
    "cancelInvitation",
    "giveRegistrationLink",
    "changeRole",
    "confirmAdministrator",
    "deactivatePerson",
    "activatePerson",
    "removePerson",
    "removePasskey",
    "getOwnPasskeys",
    "getBackupSettings",
    "changeBackupSettings",
    "countDeletedBackups",
    "getSeals",
    "chooseSeals",
    "getRestore",
    "startRestore",
    "getRestoreFiles",
    "checkBackupFile",
    "forgetBackupFile",
    "undoRestore",
    "deleteArchive",
    "confirmRestoredPeople",
    "nameRestoredAdministrator",
    "createRestoredAdministrator",
    "openRestoredAdministrator",
    "openOwnPasskey",
    "getKeys",
    "rotateKeys",
    "keepCheckCode",
    "makeRecoveryKey",
    "forgetRecoveryKey",
    "confirmRecoveryKey",
    "pauseOrnis",
    "resumeOrnis",
];

/// The names of those that reach their door.
pub fn done() -> impl Iterator<Item = &'static str> {
    DONE.iter().map(|(name, _)| *name)
}

/// The body of `call` as `T` writes it; what is not of the document is refused.
pub(super) fn body<T: DeserializeOwned>(call: &Call) -> Result<T, Refusal> {
    let body = call.body.clone().ok_or(Refusal::malformed())?;
    serde_json::from_value(body).map_err(|_| Refusal::malformed())
}

/// Whether `call` waits for a fresh sign-in. One that is left waits for none: nothing would follow it.
pub(super) fn needs_confirmation(call: &Call) -> Result<bool, Refusal> {
    find(&call.operation).map(|_| true)
}

/// What does the operation `name`.
fn find(name: &str) -> Result<Does, Refusal> {
    let found = DONE.iter().find(|(known, _)| *known == name);
    found.map(|(_, does)| *does).ok_or(Refusal::new(503))
}

/// Do `call`.
pub(super) fn answer(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    find(&call.operation)?(behind, call, fresh)
}

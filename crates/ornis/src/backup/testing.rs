//! The restore test (BKP-3): the last good backup, opened where only the module under test reads it. It starts no module,
//! and changes nothing of the installation, so it is no task of the record.

use super::call::{Ask, HelperError, ask};
use super::doors::{BackupDoors, OWN_PART, absent, incomplete};
use super::kept::{Ended, KeptBackup, Tested};
use super::making::Backups;
use super::stream::Reading;
use ornis_backup::BackupInstant;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_durable::DiskError;
use ornis_findings::Code;
use ornis_module::{Owner, ServiceName};
use ornis_random::TaskIdentifier;
use ornis_task::Failure;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use zeroize::Zeroizing;

/// Why a test did not end well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotTested {
    /// There is no good backup in the folder.
    NoBackup,
    /// The key that a person typed does not open it: nothing is said of the backup (`ORN_BKP_KEY_WRONG`).
    WrongKey,
    /// The folder is not there: nothing is said of the backup (BKP-1.7).
    NoFolder(PathBuf),
    /// It failed: why.
    Failed(Failure),
}

impl NotTested {
    /// The same as the failure of its task.
    pub(super) fn into_failure(self) -> Failure {
        match self {
            Self::NoBackup | Self::WrongKey => failed(),
            Self::NoFolder(folder) => absent(&folder),
            Self::Failed(failure) => failure,
        }
    }
}

impl From<Failure> for NotTested {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

impl From<DiskError> for NotTested {
    fn from(error: DiskError) -> Self {
        Self::Failed(error.into())
    }
}

/// The failure of a test (BKP-3.3).
fn failed() -> Failure {
    Failure::Error(ErrorMessage::new(
        ErrorKey::BACKUP_TEST,
        Some(Code::BackupTestFailed.as_str()),
    ))
}

/// What `error` is for a test with `recovery`.
fn of_helper(error: &HelperError, recovery: Option<&Zeroizing<String>>) -> NotTested {
    let is_key = |code: &str| recovery.is_some() && code == Code::BackupKeyWrong.as_str();
    match error {
        HelperError::Refused(answer) if answer.code.as_deref().is_some_and(is_key) => NotTested::WrongKey,
        _ => failed().into(),
    }
}

impl BackupDoors {
    fn test_of(
        &self,
        task: TaskIdentifier,
        backup: &KeptBackup,
        recovery: Option<&Zeroizing<String>>,
    ) -> Result<(), NotTested> {
        let (_, disk) = self.folder().map_err(|_| NotTested::NoFolder(backup.folder.clone()))?;
        let free = self.exchange.room()?.free;
        if free < backup.bytes {
            let code = Some(Code::BackupSpace.as_str());
            let needed = backup.bytes;
            return Err(Failure::NoRoom { code, needed, free }.into());
        }
        let ask_with = |operation: &Ask| {
            let file = disk.reader(&backup.file()?)?.ok_or(DiskError::Missing)?;
            let answer = ask(self.helper.as_ref(), task, operation, &mut Reading::new(file));
            answer.map_err(|error| of_helper(&error, recovery))
        };
        // Without what a person types between the groups, nothing of it is written in another way, which whoever reads the
        // message would keep apart; and it never grows, so no part of it stays where it was before.
        let key = || {
            recovery.map(|typed| {
                let mut key = Zeroizing::new(String::with_capacity(typed.len()));
                key.extend(typed.chars().filter(|letter| !letter.is_whitespace()));
                key
            })
        };
        let checked = ask_with(&Ask::Check { recovery: key() })?;
        if checked.instant != Some(backup.instant.written()) {
            return Err(failed().into());
        }
        ask_with(&Ask::Open { recovery: key() })?;
        for module in checked.modules.unwrap_or_default() {
            let command = verify_command(&module).ok_or_else(failed)?;
            self.run(task, &command).map_err(|_| failed())?;
        }
        Ok(())
    }
}

/// The command of `module` that verifies a copy of it.
fn verify_command(module: &str) -> Option<ServiceName> {
    let known = ornis_findings::Module::ALL
        .into_iter()
        .find(|known| known.as_str() == module)?;
    Some(Owner::Module(known).command("verify_backup"))
}

impl Backups {
    /// Test the last good backup of the folder: with the key of the computer, or with the `recovery` key that a person
    /// typed (BKP-3.2), which is kept nowhere.
    pub fn test(&self, recovery: Option<&Zeroizing<String>>) -> Result<(), NotTested> {
        let doors = &self.doors;
        let backup = doors.kept.now().last_good().cloned().ok_or(NotTested::NoBackup)?;
        let task = TaskIdentifier::draw(doors.randomness.as_ref()).map_err(|_| incomplete(OWN_PART))?;
        let tested = doors.test_of(task, &backup, recovery);
        // Whatever happened, no copy of the state stays.
        doors.clear_copies(task);
        let cleared = !doors.has_copies.load(Ordering::SeqCst);
        let ended = tested.and(cleared.then_some(()).ok_or_else(|| failed().into()));
        if !matches!(ended, Err(NotTested::WrongKey | NotTested::NoFolder(_))) {
            let tested = Tested {
                instant: BackupInstant::of(doors.clock.now()),
                backup: backup.instant,
                outcome: if ended.is_ok() { Ended::Good } else { Ended::Failed },
            };
            // On a full disk the notice says it.
            let _kept = doors.kept.change(|kept| kept.tested = Some(tested));
        }
        ended
    }
}

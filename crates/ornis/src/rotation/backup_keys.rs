//! The keys of the backups (BKP-2.6, BKP-2.11): the backup helper makes each one, and it decides when it counts.

use crate::backup::{Answer, Ask, BackupDoors};
use ornis_key_rotation::{Changed, Done, Finished, KeyError};
use ornis_random::TaskIdentifier;

/// What went wrong with the helper is no error that a person corrects.
const FAILED: KeyError = KeyError(None);

fn ask(doors: &BackupDoors, task: TaskIdentifier, operation: &Ask) -> Result<Answer, KeyError> {
    doors.ask(task, operation).map_err(|_| FAILED)
}

/// The signing key and the installation key: the new ones wait for the next good backup.
pub struct BackupKeys(pub BackupDoors);

impl Finished for BackupKeys {
    fn identifier(&self) -> &'static str {
        "backup-keys"
    }

    /// The last good backup may be of keys that wait since another rotation: they take their place first, or nobody could open
    /// it in this computer any more.
    fn finish(&self, task: TaskIdentifier) -> Done {
        if let Some(last) = self.0.kept.now().last_good() {
            let backup = last.instant.written();
            ask(&self.0, task, &Ask::SettleComputerKeys { backup })?;
        }
        ask(&self.0, task, &Ask::MakeComputerKeys {}).map(drop)
    }
}

/// The new recovery key while it waits: the task that is undone forgets it.
pub struct WaitingRecoveryKey {
    /// The way to the helper.
    pub doors: BackupDoors,
    /// Its public half.
    pub recipient: String,
}

impl WaitingRecoveryKey {
    fn waits(&self, task: TaskIdentifier) -> Done {
        let told = ask(&self.doors, task, &Ask::Describe {})?;
        let is_it = told.waiting_recipient.as_deref() == Some(&self.recipient);
        is_it.then_some(()).ok_or(FAILED)
    }
}

impl Changed for WaitingRecoveryKey {
    fn identifier(&self) -> &'static str {
        "waiting-recovery-key"
    }

    fn check(&self, task: TaskIdentifier) -> Vec<KeyError> {
        self.waits(task).err().into_iter().collect()
    }

    fn change(&self, task: TaskIdentifier) -> Done {
        self.waits(task)
    }

    fn verify(&self, _: TaskIdentifier) -> Done {
        Ok(())
    }

    fn undo(&self, task: TaskIdentifier) -> Done {
        ask(&self.doors, task, &Ask::ForgetRecoveryKey {}).map(drop)
    }

    fn forget(&self, _: TaskIdentifier) -> Done {
        Ok(())
    }
}

/// The new recovery key in force: the root key is sealed to it already.
pub struct ConfirmRecoveryKey {
    /// The way to the helper.
    pub doors: BackupDoors,
    /// Its public half.
    pub recipient: String,
}

impl Finished for ConfirmRecoveryKey {
    fn identifier(&self) -> &'static str {
        "confirm-recovery-key"
    }

    fn finish(&self, task: TaskIdentifier) -> Done {
        let told = ask(&self.doors, task, &Ask::ConfirmRecoveryKey {})?;
        let is_it = told.recipient.as_deref() == Some(&self.recipient);
        is_it.then_some(()).ok_or(FAILED)
    }
}

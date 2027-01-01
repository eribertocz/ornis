//! What a backup and a restore test say in the notices.

use super::kept::KeptBackup;
use super::making::{Backups, NotMade};
use super::testing::NotTested;
use crate::network::Change;
use ornis_notices::Cause;
use std::time::SystemTime;

/// What a backup says in the notices.
pub fn told_of(backups: &Backups, made: &Result<KeptBackup, NotMade>) -> Vec<Change> {
    let absent = |folder: String| Cause::BackupFolderAbsent { folder };
    let known = backups.doors.kept.now();
    let folder = known.folder.map(|folder| folder.path.display().to_string());
    match made {
        Err(NotMade::NotReady | NotMade::Busy | NotMade::Held) => Vec::new(),
        Err(NotMade::Failed(failure)) => {
            let is_absent = failure.key() == Some(ornis_catalog::ErrorKey::BACKUP_FOLDER_ABSENT);
            let cause = folder.filter(|_| is_absent).map_or(Cause::BackupFailed, absent);
            vec![Change::Happened(cause)]
        }
        Ok(made) => {
            let mut changes = vec![
                Change::Solved(Cause::BackupFailed),
                Change::Solved(Cause::BackupMissed {
                    next: SystemTime::UNIX_EPOCH,
                }),
            ];
            // Those of every folder: the one before is no longer used.
            let folders = known.backups.iter().map(|backup| backup.folder.display().to_string());
            changes.extend(folders.chain(folder).map(absent).map(Change::Solved));
            changes.push(if backups.is_room_low(made) {
                Change::Found(Cause::BackupRoomLow)
            } else {
                Change::Solved(Cause::BackupRoomLow)
            });
            changes
        }
    }
}

/// What a test says in the notices.
pub fn told_of_test(tested: &Result<(), NotTested>, is_with_recovery: bool) -> Vec<Change> {
    match tested {
        Ok(()) => {
            let recovery = is_with_recovery.then_some(Change::Solved(Cause::RecoveryKeyTest));
            [Change::Solved(Cause::RestoreTestFailed)]
                .into_iter()
                .chain(recovery)
                .collect()
        }
        Err(NotTested::NoBackup | NotTested::WrongKey) => Vec::new(),
        Err(NotTested::NoFolder(folder)) => {
            let folder = folder.display().to_string();
            vec![Change::Found(Cause::BackupFolderAbsent { folder })]
        }
        Err(NotTested::Failed(_)) => vec![Change::Happened(Cause::RestoreTestFailed)],
    }
}

//! The folder of the backups (BKP-1.8): it is checked before anything changes, and used once `ornis` sees it.

use super::doors::BackupDoors;
use crate::office::OfficeError;
use crate::updater_call::{Action, Operation, UpdaterError, Usage, ask_for};
use ornis_catalog::{ErrorKey, ErrorMessage, Key};
use ornis_findings::Code;
use ornis_module::{ServiceName, System};
use ornis_random::TaskIdentifier;
use std::path::Path;

/// Why a folder was not allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotAllowed {
    /// It cannot be used: what a person reads, and the next step of its own when its disk is the cause.
    Refused(ErrorMessage, Option<Key>),
    /// The updater did not answer.
    Updater(UpdaterError),
}

/// The next step of a refusal, by the word of the updater.
fn next_step(reason: &str) -> Option<Key> {
    match reason {
        "folder-no-owners" => Some(Key::FOLDER_REFUSED_NO_OWNERS),
        "folder-fat32" => Some(Key::FOLDER_REFUSED_FAT32),
        "folder-not-mounted-at-start" => Some(Key::FOLDER_REFUSED_NOT_MOUNTED),
        _ => None,
    }
}

impl BackupDoors {
    /// Let the updater make the folder of the backups in `chosen` (PRC-5.2, operation 8). What the person has to read before
    /// it is used: `folder.no-owners`, for a disk that keeps no owner of its files. The folder in use does not change.
    pub fn allow(&self, chosen: &Path) -> Result<Option<Key>, NotAllowed> {
        let folder = chosen.display().to_string();
        let task = TaskIdentifier::draw(self.randomness.as_ref());
        let task = task.map_err(|_| NotAllowed::Updater(UpdaterError::Answer))?;
        let operation = Operation::AllowFolder {
            folder: folder.clone(),
            usage: Usage::Backups,
        };
        match ask_for(self.office.updater.as_ref(), task, &operation) {
            Ok(answer) => Ok((answer.keeps_owners == Some(false)).then_some(Key::FOLDER_NO_OWNERS)),
            Err(UpdaterError::Refused(answer)) if answer.code.as_deref() == Some(Code::FolderRefused.as_str()) => {
                let error = ErrorMessage::new(ErrorKey::FOLDER_REFUSED, Some(Code::FolderRefused.as_str()));
                let next = answer.reason.as_deref().and_then(next_step);
                Err(NotAllowed::Refused(error.with("folder", folder), next))
            }
            Err(error) => Err(NotAllowed::Updater(error)),
        }
    }

    /// Use the folder `chosen` of the configuration, when it is another than the one in use. The backups of that one stay
    /// where they are, and in the list. Whether `ornis` has to start again to see it.
    pub(super) fn follow_configuration(&self, chosen: &Path) -> bool {
        if self.kept.now().folder.is_some_and(|folder| folder.path == chosen) || self.adopt(chosen).is_ok() {
            return false;
        }
        self.allow(chosen).is_ok() && self.adopt(chosen).is_err() && self.sees_folders_at_its_start()
    }

    /// Whether the service of `ornis` sees a new folder of a person only when it starts, as a unit of Linux.
    pub(super) fn sees_folders_at_its_start(&self) -> bool {
        self.office.layout().system() == System::Linux
    }

    /// Start `ornis` itself again. It returns before that: `ornis` is stopped cleanly meanwhile.
    pub(super) fn start_ornis_again(&self) {
        let doors = self.clone();
        let restarting = move || {
            let task = TaskIdentifier::draw(doors.randomness.as_ref()).ok()?;
            let restarted: Result<(), OfficeError> = doors.act(task, &ServiceName::ornis(), Action::Restart);
            restarted.ok()
        };
        // Without a thread nobody starts it again, and the folder is not there until a person does.
        let _started = std::thread::Builder::new().name("restart".to_owned()).spawn(restarting);
    }
}

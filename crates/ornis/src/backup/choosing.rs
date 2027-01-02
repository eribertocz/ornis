//! The folder of the backups (BKP-1.8): it is checked before anything changes, and used once `ornis` sees it.

use super::doors::BackupDoors;
use crate::office::OfficeError;
use crate::updater_call::{Action, Operation, UpdaterError, Usage, ask_for};
use ornis_catalog::{ErrorKey, ErrorMessage, Key};
use ornis_durable::{DiskError, FileName};
use ornis_findings::Code;
use ornis_local_call::Caller;
use ornis_module::{ServiceName, System};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_schedule::ASK_AGAIN;
use ornis_services::{is_hidden_from_ornis, may_be_chosen, system_folders};
use ornis_task::{Failure, LOCK_FILE};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Why a folder was not allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotAllowed {
    /// It cannot be used: what a person reads, and the next step of its own when its disk is the cause.
    Refused(ErrorMessage, Option<Key>),
    /// The updater did not answer.
    Updater(UpdaterError),
}

/// Why the folder that a person chose is not used. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotChosen {
    /// It is not allowed.
    NotAllowed(NotAllowed),
    /// It has no room for one backup like the last good one (`ORN_BKP_SPACE`).
    NoRoom(Failure),
}

/// The folder that the configuration says, which a person may change while the program runs. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct WantedFolder(Arc<Mutex<Option<PathBuf>>>);

impl WantedFolder {
    /// The folder `chosen`, when the configuration has one.
    pub fn new(chosen: Option<PathBuf>) -> Self {
        Self(Arc::new(Mutex::new(chosen)))
    }

    /// The one of now.
    pub fn now(&self) -> Option<PathBuf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Want `folder` from now on: the backups follow it at their next look.
    pub fn set(&self, folder: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder);
    }
}

/// The longest wait between two questions to the updater for a folder that it refuses.
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

/// The folder of the configuration, until it is the one in use.
pub(super) struct Chosen {
    /// It.
    pub folder: PathBuf,
    /// Whether the updater made the folder of the backups in it.
    is_allowed: bool,
    /// Whether it is in use, and `ornis` started again because of it and could not write in it all the same.
    pub was_repaired: bool,
    /// When the updater is asked next, on the clock of the waits, and how long after that again: each refusal leaves a line
    /// in its log.
    next: Duration,
    wait: Duration,
}

impl Chosen {
    /// The folder `folder`, which was not looked at yet.
    pub const fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            is_allowed: false,
            was_repaired: false,
            next: Duration::ZERO,
            wait: ASK_AGAIN,
        }
    }
}

/// What came of the folder of the configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Followed {
    /// The backups go there.
    InUse,
    /// It is made, and `ornis` sees it once it starts again.
    SeenAtTheNextStart,
    /// It cannot be used now.
    Absent,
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

/// The folder `chosen` is refused, and `next` is what the person can do.
fn refused(chosen: &Path, next: Option<Key>) -> NotAllowed {
    let error = ErrorMessage::new(ErrorKey::FOLDER_REFUSED, Some(Code::FolderRefused.as_str()));
    NotAllowed::Refused(error.with("folder", chosen.display().to_string()), next)
}

/// Let the updater, at the other end of `updater`, make the folder of `usage` in `chosen` (PRC-5.2, operation 8). What the
/// person has to read before it is used: `folder.no-owners`, for a disk that keeps no owner of its files.
pub fn allow_folder(
    updater: &dyn Caller,
    randomness: &dyn Randomness,
    (chosen, usage): (&Path, Usage),
) -> Result<Option<Key>, NotAllowed> {
    let task = TaskIdentifier::draw(randomness).map_err(|_| NotAllowed::Updater(UpdaterError::Answer))?;
    let operation = Operation::AllowFolder {
        folder: chosen.display().to_string(),
        usage,
    };
    match ask_for(updater, task, &operation) {
        Ok(answer) => Ok((answer.keeps_owners == Some(false)).then_some(Key::FOLDER_NO_OWNERS)),
        Err(UpdaterError::Refused(answer)) if answer.code.as_deref() == Some(Code::FolderRefused.as_str()) => {
            Err(refused(chosen, answer.reason.as_deref().and_then(next_step)))
        }
        Err(error) => Err(NotAllowed::Updater(error)),
    }
}

impl BackupDoors {
    /// Whether the text of `chosen` is that of a folder of a person. It is asked before anything is opened: Windows would sign in to
    /// another computer as soon as it looks at a path of it.
    pub(crate) fn check_path(&self, chosen: &Path) -> Result<(), NotAllowed> {
        let is_one = may_be_chosen(chosen, self.office.layout(), &system_folders());
        is_one.then_some(()).ok_or_else(|| refused(chosen, None))
    }

    /// The files of the folder of the backups in `chosen`, whatever they are named, to be read only: nothing else changes, and the
    /// folder in use stays as it is (BKP-5.1). One that may not be read has none.
    pub(crate) fn files_to_read(&self, chosen: &Path) -> Vec<(FileName, u64)> {
        let read = || self.volumes.folder(chosen).and_then(|disk| disk.files()).ok();
        // The one in use was looked at when it was chosen.
        let is_in_use = self.kept.now().folder.is_some_and(|folder| folder.path == chosen);
        if let Some(files) = is_in_use.then(read).flatten() {
            return files;
        }
        if self.check_path(chosen).is_err() {
            return Vec::new();
        }
        let asked = (chosen, Usage::ReadBackups);
        let allowed = allow_folder(self.office.updater.as_ref(), self.randomness.as_ref(), asked);
        // A file, or a disk, that takes no right is no failure of the updater: then `ornis` reads what it may. Whatever else failed,
        // nobody looked at what the folder really is, which may be a closed one or another computer, and nobody opens it.
        allowed.ok().and_then(|_| read()).unwrap_or_default()
    }

    /// Let the updater make the folder of the backups in `chosen`, which has the permission from then on, and no other.
    pub fn allow(&self, chosen: &Path) -> Result<Option<Key>, NotAllowed> {
        let asked = (chosen, Usage::Backups);
        allow_folder(self.office.updater.as_ref(), self.randomness.as_ref(), asked)
    }

    /// Everything that is looked at before `chosen` is the folder of the backups (BKP-1.8): it has room for one like the last good
    /// one, where `ornis` sees it already, and the updater allows it. What the person has to read of its disk. When it is refused,
    /// the folder in use has its permission.
    pub fn try_folder(&self, chosen: &Path) -> Result<Option<Key>, NotChosen> {
        self.check_path(chosen).map_err(NotChosen::NotAllowed)?;
        // Before the permission goes to it.
        self.check_room(chosen)?;
        let allowed = self.allow(chosen).map_err(NotChosen::NotAllowed);
        // It may be seen only now.
        let tried = allowed.and_then(|to_read| self.check_room(chosen).map(|()| to_read));
        if tried.is_err() {
            self.allow_again();
        }
        tried
    }

    /// Give the permission to the folder in use again, after another one that is not used had it.
    pub(crate) fn allow_again(&self) {
        if let Some(folder) = self.kept.now().folder {
            // What fails here is told when its next backup cannot be written.
            let _allowed = self.allow_used(&folder.path);
        }
    }

    /// Give the permission to the folder of the backups in `chosen`, which was in use before. It is never made (BKP-1.7).
    fn allow_used(&self, chosen: &Path) -> bool {
        let asked = (chosen, Usage::BackupsAgain);
        allow_folder(self.office.updater.as_ref(), self.randomness.as_ref(), asked).is_ok()
    }

    fn check_room(&self, chosen: &Path) -> Result<(), NotChosen> {
        let needed = self.kept.now().last_good().map_or(0, |backup| backup.bytes);
        match self.volumes.room(chosen) {
            Ok(room) if room.free < needed => Err(NotChosen::NoRoom(Failure::NoRoom {
                code: Some(Code::BackupSpace.as_str()),
                needed,
                free: room.free,
            })),
            _ => Ok(()),
        }
    }

    /// Use the folder `chosen` of the configuration, when it is another than the one in use. The backups of that one stay
    /// where they are, and in the list.
    pub(super) fn follow_configuration(&self, chosen: &mut Chosen) -> Followed {
        let is_in_use = self
            .kept
            .now()
            .folder
            .is_some_and(|folder| folder.path == chosen.folder);
        if is_in_use {
            return self.keep_using(chosen);
        }
        if self.adopt(&chosen.folder).is_ok() {
            return Followed::InUse;
        }
        // The updater makes it once: after that, it is there or its disk is gone.
        let now = self.monotonic.elapsed();
        if !chosen.is_allowed && now >= chosen.next {
            chosen.is_allowed = self.allow(&chosen.folder).is_ok();
            chosen.next = now + chosen.wait;
            chosen.wait = (chosen.wait * 2).min(LONGEST_WAIT);
        }
        if chosen.is_allowed && self.adopt(&chosen.folder).is_ok() {
            Followed::InUse
        } else if chosen.is_allowed && self.sees_folders_at_its_start() {
            Followed::SeenAtTheNextStart
        } else {
            Followed::Absent
        }
    }

    /// The folder in use is the `chosen` one: when it is there and `ornis` may not write in it any more, because a cut left the
    /// permission with another one, it is allowed again, once: not again at the next start when that was not the cause.
    fn keep_using(&self, chosen: &mut Chosen) -> Followed {
        // Where the unit hides the folders of persons, one without its permission is not there at all.
        let is_hidden = self.sees_a_disk_at_its_start(&chosen.folder);
        let may_write = || match self.write_in_use() {
            Err(DiskError::Refused | DiskError::Failed(_)) => false,
            Err(DiskError::Missing) => !is_hidden || self.volumes.folder(&chosen.folder).is_ok(),
            _ => true,
        };
        if chosen.was_repaired || may_write() {
            return Followed::InUse;
        }
        if !chosen.is_allowed {
            chosen.is_allowed = self.allow_used(&chosen.folder);
            if !chosen.is_allowed || may_write() {
                return Followed::InUse;
            }
        }
        if self.sees_folders_at_its_start() {
            Followed::SeenAtTheNextStart
        } else {
            Followed::InUse
        }
    }

    /// Whether the service of `ornis` sees a new folder of a person only when it starts, as a unit of Linux.
    pub(super) fn sees_folders_at_its_start(&self) -> bool {
        self.office.layout().system() == System::Linux
    }

    /// Whether it sees a disk that comes in `folder` only when it starts: anywhere else its unit sees it at once.
    pub(super) fn sees_a_disk_at_its_start(&self, folder: &Path) -> bool {
        self.sees_folders_at_its_start() && is_hidden_from_ornis(folder)
    }

    /// Whether a task runs now. What cannot be known counts as one.
    pub(super) fn has_a_task(&self) -> bool {
        let lock = FileName::new(LOCK_FILE).ok_or(DiskError::Refused);
        !matches!(lock.and_then(|lock| self.kept.state().lock(&lock)), Ok(Some(_)))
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

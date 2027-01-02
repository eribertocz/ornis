//! Making a backup (BKP-1.2, BKP-1.5): what has to be right before it, the task, and what is kept of one that failed.

use super::call::{Ask, HelperError};
use super::doors::{BackupDoors, OWN_PART, absent, failure_of, incomplete};
use super::keeping::delete_old;
use super::kept::{Ended, KeptBackup, Kind};
use super::steps::{Making, steps, unfinished};
use super::told::told_of;
use crate::network::Change;
use ornis_backup::{BackupInstant, FileDigest, Kept};
use ornis_durable::{DiskError, Room, RoomSource};
use ornis_findings::Code;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Actor, Target};
use ornis_task::{Assistant, Assistants, Engine, Failure, Parameters, RoomNeeded, Settled, TaskError};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The identifier of the task.
pub const BACKUP_TASK: &str = "backup";
/// How long it should take, when nobody knows it yet.
const EXPECTED: Duration = Duration::from_secs(30 * 60);
/// For how many more backups the folder has room before a notice (BKP-1.5).
const FEW: u64 = 3;

/// How many backups are kept (BKP-1.1), which a person may change while the program runs. Its copies are the same.
#[derive(Clone, Debug)]
pub struct Keep(Arc<Mutex<Kept>>);

impl From<Kept> for Keep {
    fn from(kept: Kept) -> Self {
        Self(Arc::new(Mutex::new(kept)))
    }
}

impl Keep {
    /// The numbers of now.
    pub fn now(&self) -> Kept {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keep `kept` from now on: the next good backup deletes the others.
    pub fn set(&self, kept: Kept) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = kept;
    }
}

/// Makes the backups of this installation.
#[derive(Clone)]
pub struct Backups {
    /// What it takes from the computer.
    pub doors: BackupDoors,
    /// How many are kept (BKP-1.1).
    pub keep: Keep,
}

/// Why no backup was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMade {
    /// No folder was chosen, or no person confirmed the recovery key yet: nothing is wrong.
    NotReady,
    /// Another task holds the lock (ADM-7.1).
    Busy,
    /// Something without a journal holds it, such as the start of one service, and gives it back soon.
    Held,
    /// It failed: why.
    Failed(Failure),
}

impl NotMade {
    /// The same as the failure of its task: what could not begin failed at something that a person cannot correct.
    pub(super) fn into_failure(self) -> Failure {
        match self {
            Self::Failed(failure) => failure,
            Self::NotReady | Self::Busy | Self::Held => Failure::Disk(DiskError::Refused),
        }
    }
}

impl From<Failure> for NotMade {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

/// The code of the registry of `failure`, as a backup shows it.
pub(super) fn code_of(failure: &Failure) -> &'static str {
    match failure {
        Failure::Error(error) => error.code().unwrap_or(Code::BackupIncomplete.as_str()),
        Failure::NoRoom { .. } | Failure::Disk(DiskError::Full) => Code::BackupSpace.as_str(),
        Failure::Disk(_) => Code::BackupIncomplete.as_str(),
    }
}

/// The disk of the folder of the backups.
struct FolderRoom(BackupDoors, PathBuf);

impl RoomSource for FolderRoom {
    fn room(&self) -> Result<Room, DiskError> {
        self.0.volumes.room(&self.1)
    }
}

impl Backups {
    /// The task, with the `room` that it needs.
    fn assistant(&self, room: Vec<RoomNeeded>) -> Option<Assistant> {
        let making = Arc::new(Making {
            doors: self.doors.clone(),
            plan: self.doors.plan()?,
            kind: Kind::Backup,
            without: Vec::new(),
            gave_back: Default::default(),
            made: Mutex::default(),
        });
        let (steps, finish_from) = steps(&making);
        Some(Assistant {
            identifier: BACKUP_TASK,
            parameters: Parameters::new(),
            action: Action::Backup,
            target: Target::new(),
            steps,
            room,
            expected: EXPECTED,
            finish_from,
        })
    }

    /// The room for `bytes` in the folder, and for the copies beside the state. On one disk, that of both.
    pub(crate) fn room(doors: &BackupDoors, folder: PathBuf, bytes: u64) -> Vec<RoomNeeded> {
        let room = FolderRoom(doors.clone(), folder);
        let is_one = matches!((room.room(), doors.exchange.room()), (Ok(one), Ok(other)) if one == other);
        let needed = |disk, bytes| RoomNeeded {
            disk,
            bytes,
            code: Some(Code::BackupSpace.as_str()),
        };
        let both = if is_one { bytes.saturating_mul(2) } else { bytes };
        vec![needed(Arc::new(room), both), needed(doors.exchange.clone(), bytes)]
    }

    /// Whether everything is there for a backup; how many bytes it would have.
    fn measured(&self, task: TaskIdentifier) -> Result<u64, NotMade> {
        let described = self.doors.ask(task, &Ask::Describe {});
        let described = described.map_err(|error| failure_of(error, OWN_PART))?;
        if described.is_confirmed != Some(true) {
            return Err(NotMade::NotReady);
        }
        match self.doors.ask(task, &Ask::Measure {}) {
            Ok(answer) => Ok(answer.bytes.unwrap_or_default()),
            Err(HelperError::Refused(answer)) if answer.reason.as_deref() == Some("no-address") => {
                Err(NotMade::NotReady)
            }
            Err(error) => Err(failure_of(error, OWN_PART).into()),
        }
    }

    /// How many bytes everything has now, for the archive of a restore.
    pub(crate) fn measure(doors: &BackupDoors) -> Result<u64, Failure> {
        let task = TaskIdentifier::draw(doors.randomness.as_ref()).map_err(|_| incomplete(OWN_PART))?;
        let measured = doors.ask_for(task, &Ask::Measure {}, OWN_PART)?;
        Ok(measured.bytes.unwrap_or_default())
    }

    /// Make a backup for `actor`, with the tasks that `engine` runs. The services that it stopped run again when it
    /// returns, or are started as soon as nothing holds them.
    pub fn make(&self, engine: &Engine, actor: Actor) -> Result<KeptBackup, NotMade> {
        let Some(folder) = self.doors.kept.now().folder else {
            return Err(NotMade::NotReady);
        };
        let made = self.doors.folder().map_err(NotMade::Failed).and_then(|(_, disk)| {
            // What a disk that was pulled out still has of an earlier one takes the room of this one.
            let unfinished = unfinished().and_then(|name| disk.remove(&name));
            unfinished.map_err(|error| NotMade::Failed(error.into()))?;
            let task = TaskIdentifier::draw(self.doors.randomness.as_ref());
            let bytes = self.measured(task.map_err(|_| incomplete(OWN_PART))?)?;
            let room = Self::room(&self.doors, folder.path.clone(), bytes);
            let assistant = self.assistant(room).ok_or_else(|| incomplete(OWN_PART))?;
            let ended = engine.run(self, &assistant, actor);
            self.doors.start_paused();
            ended.map_err(|error| match error {
                TaskError::Busy(_) => NotMade::Busy,
                TaskError::Held => NotMade::Held,
                TaskError::Refused(failures) => {
                    NotMade::Failed(failures.into_iter().next().unwrap_or_else(|| incomplete(OWN_PART)))
                }
                TaskError::Undone(failure) => NotMade::Failed(failure),
                TaskError::Disk(error) => NotMade::Failed(error.into()),
                _ => NotMade::Failed(incomplete(OWN_PART)),
            })?;
            let last = self.doors.kept.now().last_good().cloned();
            let last = last.ok_or_else(|| absent(&folder.path))?;
            self.leave_only_the_new(&last);
            Ok(last)
        });
        if let Err(NotMade::Failed(failure)) = &made {
            self.keep_failed(folder.path, failure);
        }
        made
    }

    /// What follows the good backup `last`, and no task undoes.
    fn leave_only_the_new(&self, last: &KeptBackup) {
        delete_old(&self.doors, last, self.keep.now());
        self.settle_keys(last);
    }

    /// The same, when a cut came between a good backup and the end of it (BKP-2.5).
    pub fn end_the_last(&self) {
        let last = self.doors.kept.now().last_good().cloned();
        last.iter().for_each(|last| self.leave_only_the_new(last));
    }

    /// Let the keys that a rotation made take their place, now that `last` is kept, when it is the backup that proved them
    /// (BKP-2.6). Without an answer they wait for the next one.
    fn settle_keys(&self, last: &KeptBackup) {
        let backup = last.instant.written();
        if let Ok(task) = TaskIdentifier::draw(self.doors.randomness.as_ref()) {
            let _waits = self.doors.ask(task, &Ask::SettleComputerKeys { backup });
        }
    }

    /// What the task that the last run left says in the notices, now that it is `settled` (PRC-7.2): a backup that a cut
    /// ended is one that failed (BKP-1.6).
    pub fn told_of_settled(&self, settled: &Settled) -> Vec<Change> {
        let Some(folder) = self
            .doors
            .kept
            .now()
            .folder
            .filter(|_| settled.assistant == BACKUP_TASK)
        else {
            return Vec::new();
        };
        let made = match self.doors.kept.now().last_good().cloned() {
            Some(made) if settled.finished => Ok(made),
            _ => {
                let failure = incomplete(OWN_PART);
                self.keep_failed(folder.path, &failure);
                Err(NotMade::Failed(failure))
            }
        };
        told_of(self, &made)
    }

    /// Keep that a backup failed: its file is gone, and the good ones stay (BKP-1.1).
    fn keep_failed(&self, folder: PathBuf, failure: &Failure) {
        let nothing = FileDigest::default().end().map(|digest| digest.to_hex());
        let failed = KeptBackup {
            instant: BackupInstant::of(self.doors.clock.now()),
            folder,
            bytes: 0,
            sha256: nothing.unwrap_or_default(),
            outcome: Ended::Failed,
            code: Some(code_of(failure).to_owned()),
            check_code: None,
            kind: Kind::Backup,
            recovery: None,
        };
        // On a full disk the notice says it.
        let _kept = self.doors.kept.change(|kept| kept.backups.push(failed));
    }

    /// Whether the folder has room for fewer than three more backups like `last` (BKP-1.5).
    pub(super) fn is_room_low(&self, last: &KeptBackup) -> bool {
        let room = self.doors.volumes.room(&last.folder);
        room.is_ok_and(|room| room.free < last.bytes.saturating_mul(FEW))
    }
}

impl Assistants for Backups {
    fn build(&self, identifier: &str, _: &Parameters) -> Option<Assistant> {
        (identifier == BACKUP_TASK).then(|| self.assistant(Vec::new()))?
    }
}

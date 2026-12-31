//! What `ornis` knows of its backups (BKP-1.9): `backups.json`, a contract (ARC-2.5) with its schema and an example in
//! `contract/`.

use ornis_backup::{BackupInstant, Good, archive_name, backup_name};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use ornis_task::HOLD_FILE;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The file.
pub const BACKUPS_FILE: &str = "backups.json";

/// The folder that a person chose, and which one it is (BKP-1.10).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptFolder {
    /// The folder, as the person chose it.
    pub path: PathBuf,
    /// The identifier that its own file has too.
    pub identifier: String,
}

/// How a backup, or a test of one, ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ended {
    /// Every part passed its check (BKP-1.6).
    Good,
    /// It did not.
    Failed,
}

/// What a file of the list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A backup, which counts and is deleted as BKP-1.1 says.
    Backup,
    /// What was before a restore (BKP-5.2): only a person deletes it, or another recovery key.
    Archive,
    /// The same without a part that nobody could read (BKP-5.13): nothing is undone from it.
    Partial,
}

/// One backup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptBackup {
    /// Its instant, which gives the name of its file.
    pub instant: BackupInstant,
    /// The folder that was chosen then.
    pub folder: PathBuf,
    /// The size of its file; 0 for one that left none.
    pub bytes: u64,
    /// The SHA-256 of its file, or that of nothing.
    pub sha256: String,
    /// How it ended.
    pub outcome: Ended,
    /// Why it failed.
    #[serde(deserialize_with = "Option::deserialize")]
    pub code: Option<String>,
    /// The check code of who signed it, which its restore asks for (BKP-2.6); none for one that left no file.
    #[serde(deserialize_with = "Option::deserialize")]
    pub check_code: Option<String>,
    /// What it is: the name of its file follows from it and from its instant.
    pub kind: Kind,
    /// The SHA-256 of the public half of the recovery key that it was made for (BKP-2.5); none for one that left no file.
    #[serde(deserialize_with = "Option::deserialize")]
    pub recovery: Option<String>,
}

impl KeptBackup {
    /// The name of its file.
    pub fn file(&self) -> Result<FileName, DiskError> {
        let name = match self.kind {
            Kind::Backup => backup_name(self.instant),
            Kind::Archive | Kind::Partial => archive_name(self.instant),
        };
        FileName::new(&name).ok_or(DiskError::Refused)
    }
}

/// The last restore test (BKP-3.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tested {
    /// When it was made.
    pub instant: BackupInstant,
    /// The backup.
    pub backup: BackupInstant,
    /// How it ended.
    pub outcome: Ended,
}

/// The document.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backups {
    version: Version<1>,
    /// The folder in use; `None` before one is chosen.
    #[serde(deserialize_with = "Option::deserialize")]
    pub folder: Option<KeptFolder>,
    /// Every backup that is not deleted, in the order in which they were made.
    pub backups: Vec<KeptBackup>,
    /// The last test.
    #[serde(deserialize_with = "Option::deserialize")]
    pub tested: Option<Tested>,
    /// When a person was last asked to try the recovery key (BKP-3.2).
    #[serde(deserialize_with = "Option::deserialize")]
    pub offered: Option<BackupInstant>,
    /// The names of the modules that a pause stopped and that nobody started again yet.
    pub paused: Vec<String>,
}

impl Backups {
    /// The backups of the folder in use; an archive never counts as one (BKP-1.1).
    pub fn here(&self) -> impl DoubleEndedIterator<Item = &KeptBackup> {
        self.here_of(Kind::Backup)
    }

    /// Every archive of the folder in use, the partial ones too.
    pub fn archives(&self) -> impl DoubleEndedIterator<Item = &KeptBackup> {
        let folder = self.folder.as_ref().map(|folder| &folder.path);
        let is_one = move |backup: &&KeptBackup| Some(&backup.folder) == folder && backup.kind != Kind::Backup;
        self.backups.iter().filter(is_one)
    }

    /// Those of the folder in use that are of `kind`.
    pub fn here_of(&self, kind: Kind) -> impl DoubleEndedIterator<Item = &KeptBackup> {
        let folder = self.folder.as_ref().map(|folder| &folder.path);
        let is_it = move |backup: &&KeptBackup| Some(&backup.folder) == folder && backup.kind == kind;
        self.backups.iter().filter(is_it)
    }

    /// The last good one of them.
    pub fn last_good(&self) -> Option<&KeptBackup> {
        self.here().rfind(|backup| backup.outcome == Ended::Good)
    }

    /// Those of the folder in use as the rule of BKP-1.1 sees them.
    pub fn to_decide(&self) -> Vec<Good> {
        let of = |backup: &KeptBackup| Good {
            instant: backup.instant,
            is_good: backup.outcome == Ended::Good,
        };
        self.here().map(of).collect()
    }

    /// The folder in use, when another one had backups and this one has no good one (BKP-1.8).
    pub fn folder_without_any(&self) -> Option<String> {
        let folder = self.folder.as_ref()?;
        let is_other = self.backups.iter().any(|backup| backup.folder != folder.path);
        (is_other && self.last_good().is_none()).then(|| folder.path.display().to_string())
    }
}

/// The document as the disk has it. Its copies are the same.
#[derive(Clone)]
pub struct BackupsFile {
    disk: Arc<dyn Disk>,
    known: Arc<Mutex<Backups>>,
}

fn file() -> Result<FileName, DiskError> {
    FileName::new(BACKUPS_FILE).ok_or(DiskError::Refused)
}

impl BackupsFile {
    /// The one of the state folder `disk`; nothing when it has no such file.
    pub fn open(disk: Arc<dyn Disk>) -> Result<Self, DocumentError> {
        let known = read_document(disk.as_ref(), &file()?)?.unwrap_or_default();
        Ok(Self {
            disk,
            known: Arc::new(Mutex::new(known)),
        })
    }

    /// The state folder.
    pub(crate) fn state(&self) -> &dyn Disk {
        self.disk.as_ref()
    }

    fn lock(&self) -> MutexGuard<'_, Backups> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What it says now.
    pub fn now(&self) -> Backups {
        self.lock().clone()
    }

    /// Read it again: a restore put another one in its place.
    pub(crate) fn read_again(&self) -> Result<(), DocumentError> {
        let found = read_document(self.disk.as_ref(), &file()?)?;
        *self.lock() = found.unwrap_or_default();
        Ok(())
    }

    /// Go on with `list`: that of the disk cannot be read. The next change writes it.
    pub(crate) fn remember(&self, list: Backups) {
        *self.lock() = list;
    }

    /// Whether a task holds services now (PRC-7.3). What cannot be known counts as held.
    pub(super) fn is_held(&self) -> bool {
        let hold = FileName::new(HOLD_FILE).ok_or(DiskError::Refused);
        !matches!(hold.and_then(|hold| self.disk.reader(&hold)), Ok(None))
    }

    /// Do `change`, on the disk when it returns. When the write fails, what the disk has is what counts (PRC-7.7).
    pub fn change(&self, change: impl FnOnce(&mut Backups)) -> Result<(), DiskError> {
        let mut known = self.lock();
        let mut changed = known.clone();
        change(&mut changed);
        if changed == *known {
            return Ok(());
        }
        let Err(error) = replace_document(self.disk.as_ref(), &file()?, &changed) else {
            *known = changed;
            return Ok(());
        };
        if let Ok(found) = read_document::<Backups>(self.disk.as_ref(), &file()?) {
            *known = found.unwrap_or_default();
        }
        Err(match error {
            DocumentError::Disk(error) => error,
            DocumentError::Format => DiskError::Refused,
        })
    }
}

//! What the helper keeps while a restore goes on (BKP-5.7), in the folder that only the system opens, and never in a backup:
//! `restore.json`, with the key of the one file that is restored, and `restore-before.json`, with the secrets, the configuration
//! and the state of ornis as they were.

use crate::kept::Kept;
use crate::places::SmallFiles;
use crate::refusal::Refusal;
use ornis_backup::{BackupError, FileKey};
use ornis_durable::Version;
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

/// The file of the restore that goes on.
pub const RESTORE_FILE: &str = "restore.json";
/// The file of what was before it.
pub const BEFORE_FILE: &str = "restore-before.json";

/// The document of [`RESTORE_FILE`].
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KeptRestore {
    version: Version<1>,
    /// Whose it is.
    pub task: String,
    /// The key of the file, which opens no other.
    pub key: Zeroizing<String>,
    /// The SHA-256 of its manifest: no other file is read in its place.
    pub manifest: String,
    /// Whether there is an installation, whose keys, record and list of backups stay (BKP-5.11).
    pub is_over: bool,
}

/// The files of each folder of before, by the name of the folder; the content of each in hexadecimal.
type Hexadecimal = BTreeMap<String, BTreeMap<String, Zeroizing<String>>>;

/// The document of [`BEFORE_FILE`].
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptBefore {
    version: Version<1>,
    task: String,
    folders: Hexadecimal,
}

/// The files of each folder of before.
pub(crate) type Before = BTreeMap<String, SmallFiles>;

fn written(content: &[u8]) -> Zeroizing<String> {
    // It never grows: a text that did would leave a part of a secret where it was before.
    let mut text = Zeroizing::new(String::with_capacity(2 * content.len()));
    for half in content.iter().flat_map(|byte| [byte >> 4, byte & 15]) {
        text.push(char::from_digit(half.into(), 16).unwrap_or('0'));
    }
    text
}

fn read(text: &str) -> Option<Zeroizing<Vec<u8>>> {
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    let digit = |byte: u8| char::from(byte).to_digit(16).and_then(|digit| u8::try_from(digit).ok());
    let mut content = Zeroizing::new(Vec::with_capacity(pairs.len()));
    for [high, low] in pairs {
        content.push(digit(*high)? << 4 | digit(*low)?);
    }
    rest.is_empty().then_some(content)
}

impl KeptRestore {
    pub fn new(task: TaskIdentifier, key: &FileKey, manifest: String, is_over: bool) -> Self {
        Self {
            version: Version,
            task: task.to_string(),
            key: key.expose(),
            manifest,
            is_over,
        }
    }

    /// The key of the file.
    pub fn file_key(&self) -> Result<FileKey, BackupError> {
        FileKey::parse(&self.key)
    }
}

impl Kept {
    /// The restore of `task` that goes on; one of another task is not its own.
    pub(crate) fn restore_of(&self, task: TaskIdentifier) -> Result<Option<KeptRestore>, Refusal> {
        let kept: Option<KeptRestore> = self.read_beside(RESTORE_FILE)?;
        Ok(kept.filter(|kept| kept.task == task.to_string()))
    }

    pub(crate) fn write_restore(&self, restore: &KeptRestore) -> Result<(), Refusal> {
        Ok(self.write_beside(RESTORE_FILE, restore)?)
    }

    /// What was before the restore of `task`, once it is kept.
    pub(crate) fn before(&self, task: TaskIdentifier) -> Result<Option<Before>, Refusal> {
        let kept: Option<KeptBefore> = self.read_beside(BEFORE_FILE)?;
        let Some(kept) = kept.filter(|kept| kept.task == task.to_string()) else {
            return Ok(None);
        };
        let of_folder = |files: BTreeMap<String, Zeroizing<String>>| -> Option<SmallFiles> {
            let files = files.into_iter();
            files.map(|(name, text)| Some((name, read(&text)?))).collect()
        };
        let folders = kept.folders.into_iter();
        let folders: Option<Before> = folders
            .map(|(folder, files)| Some((folder, of_folder(files)?)))
            .collect();
        Ok(Some(folders.ok_or(ornis_durable::DocumentError::Format)?))
    }

    pub(crate) fn write_before(&self, task: TaskIdentifier, before: &Before) -> Result<(), Refusal> {
        let of_folder = |files: &SmallFiles| {
            let files = files.iter();
            files.map(|(name, content)| (name.clone(), written(content))).collect()
        };
        let folders = before.iter();
        let kept = KeptBefore {
            version: Version,
            task: task.to_string(),
            folders: folders
                .map(|(folder, files)| (folder.clone(), of_folder(files)))
                .collect(),
        };
        Ok(self.write_beside(BEFORE_FILE, &kept)?)
    }

    /// The restore is over: what was before goes first, so that a cut leaves nothing that would be brought back later.
    pub(crate) fn forget_restore(&self) -> Result<(), Refusal> {
        for name in [BEFORE_FILE, RESTORE_FILE] {
            self.remove_beside(name)?;
        }
        Ok(())
    }
}

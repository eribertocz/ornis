//! What the helper keeps while a restore goes on (BKP-5.7), in the folder that only the system opens, and never in a backup:
//! `restore.json`, with the key of the one file that is restored, and beside it `restore/`, whose `before.json` has the secrets,
//! the configuration and the state of ornis as they were.

use crate::kept::Kept;
use crate::places::SmallFiles;
use crate::refusal::Refusal;
use ornis_backup::{BackupError, FileKey};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, SystemDisk, Version, read_document, replace_document};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use zeroize::Zeroizing;

/// The file of the restore that goes on.
pub const RESTORE_FILE: &str = "restore.json";
/// The folder of what was before it.
pub const BEFORE_FOLDER: &str = "restore";
/// The file in that folder.
pub const BEFORE_FILE: &str = "before.json";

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

fn before_file() -> Result<FileName, DocumentError> {
    FileName::new(BEFORE_FILE).ok_or(DocumentError::Format)
}

/// The folder [`BEFORE_FOLDER`], which is there only while a restore goes on.
#[derive(Clone)]
pub enum BeforeFolder {
    /// The one of this path.
    System(PathBuf),
    /// One in memory, for tests.
    Memory(Arc<dyn Disk>),
}

impl BeforeFolder {
    fn open(&self) -> Option<Arc<dyn Disk>> {
        match self {
            Self::System(path) => path.is_dir().then(|| Arc::new(SystemDisk::new(path)) as Arc<dyn Disk>),
            Self::Memory(disk) => Some(disk.clone()),
        }
    }

    /// The folder, made as closed as the one that it is in: another account would not reach it there.
    fn make(&self) -> Result<Arc<dyn Disk>, DocumentError> {
        if let (Self::System(path), None) = (self, self.open()) {
            let mut folder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
            folder.create(path).map_err(DiskError::from)?;
        }
        Ok(self.open().ok_or(DiskError::Missing)?)
    }

    fn remove(&self, file: &FileName) -> Result<(), DocumentError> {
        let Some(folder) = self.open() else { return Ok(()) };
        folder.remove(file)?;
        match self {
            Self::System(path) => Ok(std::fs::remove_dir_all(path).map_err(DiskError::from)?),
            Self::Memory(_) => Ok(()),
        }
    }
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
        let Some(folder) = self.before.open() else {
            return Ok(None);
        };
        let kept: Option<KeptBefore> = read_document(folder.as_ref(), &before_file()?)?;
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
        Ok(Some(folders.ok_or(DocumentError::Format)?))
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
        Ok(replace_document(self.before.make()?.as_ref(), &before_file()?, &kept)?)
    }

    /// The restore is over: what was before goes first, so that a cut leaves nothing that would be brought back later.
    pub(crate) fn forget_restore(&self) -> Result<(), Refusal> {
        self.before.remove(&before_file()?)?;
        Ok(self.remove_beside(RESTORE_FILE)?)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "a test: a failed expectation is a failed test")]
mod tests {
    use super::*;

    #[test]
    fn bkp_5_7_the_folder_of_before_is_closed_and_goes_with_the_restore() {
        let own = std::env::temp_dir().join(format!("ornis-before-{}", std::process::id()));
        std::fs::create_dir_all(&own).expect("a folder");
        let path = own.join(BEFORE_FOLDER);
        let folder = BeforeFolder::System(path.clone());
        let file = before_file().expect("a name");
        assert!(folder.open().is_none());
        assert_eq!(folder.remove(&file), Ok(()), "there is nothing to remove");
        for content in [b"one", b"two"] {
            // Made once, and used again after a cut.
            let disk = folder.make().expect("made");
            disk.write(&file, content).expect("written");
            let read = folder.open().expect("open").read(&file).expect("read");
            assert_eq!(read.as_deref(), Some(&content[..]));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).expect("there").permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        assert_eq!(folder.remove(&file), Ok(()));
        assert!(!path.exists());
        std::fs::remove_dir_all(&own).expect("removed");
    }
}

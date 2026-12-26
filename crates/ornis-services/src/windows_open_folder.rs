//! A folder of Windows held open. While it is, nobody renames, deletes or replaces it, and every folder above it is held
//! too, so its path is still its own; and what is opened in it says itself where it is.

use crate::foreign::open_foreign;
use crate::open_folder::NameKind;
use ornis_windows::{PinnedFolder, names_of, path_of};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The attribute of a link, of any kind (`FILE_ATTRIBUTE_REPARSE_POINT`).
const LINK: u32 = 0x400;

/// The folder. Those above it are held by who walks through them.
#[derive(Debug)]
pub struct OpenFolder {
    folder: PinnedFolder,
    /// The path that the system gives for it.
    path: PathBuf,
}

impl OpenFolder {
    /// The folder `path`, whose parent only the system writes.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let folder = PinnedFolder::open(path, false)?;
        let path = folder.path()?;
        Ok(Self { folder, path })
    }

    /// Whether what is open, whose path is `found`, is `name` of this folder: an account may turn an empty folder of its
    /// own into a link, also one that is held.
    fn has(&self, found: &Path, name: &OsStr) -> std::io::Result<()> {
        let is_there = self.folder.is_plain()? && found == self.path.join(name);
        is_there.then_some(()).ok_or_else(|| ErrorKind::InvalidData.into())
    }

    /// Every name in it, and what it is.
    pub fn names(&self) -> std::io::Result<Vec<(OsString, NameKind)>> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(&self.path)? {
            let entry = entry?;
            // Of the entry itself, so that a link is only a link.
            let found = match entry.metadata() {
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                found => found?,
            };
            let kind = match (found.file_attributes() & LINK != 0, found.is_dir(), found.is_file()) {
                (false, true, _) => NameKind::Folder,
                (false, _, true) => NameKind::File,
                _ => NameKind::Other,
            };
            names.push((entry.file_name(), kind));
        }
        Ok(names)
    }

    /// Open the folder `name` of it, and nothing that has its name but is none.
    pub fn folder(&self, name: &OsStr) -> std::io::Result<Self> {
        let folder = Self::open(&self.path.join(name))?;
        self.has(&folder.path, name)?;
        Ok(folder)
    }

    /// Open the regular file `name` of it, with its size: one with a single name.
    pub fn file(&self, name: &OsStr) -> std::io::Result<(File, u64)> {
        let file = open_foreign(&self.path.join(name))?;
        self.has(&path_of(&file)?, name)?;
        // A second name may be that of a file of another place.
        let bytes = file.metadata()?.len();
        let is_alone = names_of(&file)? == 1;
        is_alone
            .then_some((file, bytes))
            .ok_or_else(|| ErrorKind::InvalidData.into())
    }
}

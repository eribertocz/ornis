//! A folder of Windows held open. While it is, nobody renames, deletes or replaces it, and every folder above it is held
//! too, so its path is still its own; and what is opened in it says itself where it is.
//!
//! Nothing looks at who owns a file, as it does on Linux: there an account may give a second name to a file that it cannot
//! read, and take the first one away. Here the system lets it do so only with a file in which it may write, and only who
//! may delete a file moves it: what an account puts in its folder is something that it could change already.

use crate::open_folder::{NameKind, Named, OpenFile};
use ornis_windows::{PinnedFolder, names_of, open_any, path_of};
use std::ffi::{OsStr, OsString};
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// The attribute of a link, of any kind (`FILE_ATTRIBUTE_REPARSE_POINT`).
const LINK: u32 = 0x400;
/// How a file is opened: the link itself (`FILE_FLAG_OPEN_REPARSE_POINT`), and with the privileges of the process where the
/// list of the file denies it (`FILE_FLAG_BACKUP_SEMANTICS`).
const AS_IT_IS: u32 = 0x0020_0000 | 0x0200_0000;

/// The folder. Those above it are held by who walks through them.
#[derive(Debug)]
pub struct OpenFolder {
    folder: PinnedFolder,
    /// The path that the system gives for it.
    path: PathBuf,
}

/// `path` in the form that the system takes as it is: any other loses the dot or the space at the end of a name.
fn long_form(path: &Path) -> PathBuf {
    let mut whole = OsString::from(r"\\?\");
    whole.push(path);
    PathBuf::from(whole)
}

impl OpenFolder {
    /// The folder `path`, whose parent only the system writes.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let folder = open_any(|| PinnedFolder::open(path, false))?;
        let path = folder.path()?;
        Ok(Self { folder, path })
    }

    /// The same, only to look at what is in it.
    pub(crate) fn to_look(path: &Path) -> std::io::Result<Self> {
        Self::open(path)
    }

    /// Whether what is open, whose path is `found`, is `name` of this folder: an account may turn an empty folder of its
    /// own into a link, also one that is held.
    fn has(&self, found: &Path, name: &OsStr) -> std::io::Result<()> {
        let is_there = self.folder.is_plain()? && found == self.path.join(name);
        is_there.then_some(()).ok_or_else(|| ErrorKind::InvalidData.into())
    }

    /// Give `visit` every name in it, until it says no more: who fills the folder decides how many there are.
    pub fn each(&self, visit: &mut dyn FnMut(Named) -> bool) -> std::io::Result<()> {
        for entry in open_any(|| std::fs::read_dir(long_form(&self.path)))? {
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
            let goes_on = visit(Named {
                name: entry.file_name(),
                kind,
                bytes: found.file_size(),
            });
            if !goes_on {
                break;
            }
        }
        Ok(())
    }

    /// Open the folder `name` of it, and nothing that has its name but is none.
    pub fn folder(&self, name: &OsStr) -> std::io::Result<Self> {
        let folder = Self::open(&long_form(&self.path.join(name)))?;
        self.has(&folder.path, name)?;
        Ok(folder)
    }

    /// Open the regular file `name` of it: one with a single name.
    pub fn file(&self, name: &OsStr) -> std::io::Result<OpenFile> {
        let path = long_form(&self.path.join(name));
        let file = open_any(|| OpenOptions::new().read(true).custom_flags(AS_IT_IS).open(&path))?;
        self.has(&path_of(&file)?, name)?;
        let found = file.metadata()?;
        // A second name may be that of a file of another place.
        if found.is_file() && found.file_attributes() & LINK == 0 && names_of(&file)? == 1 {
            OpenFile::new(file)
        } else {
            Err(ErrorKind::InvalidData.into())
        }
    }
}

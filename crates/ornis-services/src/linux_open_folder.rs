//! A folder of Linux held open. Everything in it is opened from it by one name, and never by a path: who fills it may put
//! another thing at that name at any moment, and what is open is what is looked at and read.

use crate::linux_ground::SYSTEM;
use crate::open_folder::{NameKind, Named, OpenFile};
use rustix::fs::{AtFlags, Dir, FileType, Gid, Mode, OFlags, Uid, fchmod, fchown, openat, statat};
use rustix::io::Errno;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::ErrorKind;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Arc;

/// The folder, and the accounts whose files it may have.
#[derive(Debug)]
pub struct OpenFolder {
    folder: OwnedFd,
    owners: Arc<[u32]>,
}

/// Every folder is opened so: itself, when it is no link.
const FOLDER: OFlags = OFlags::DIRECTORY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::RDONLY)
    .union(OFlags::CLOEXEC);

impl OpenFolder {
    /// The folder `path`, whose parent only the system writes, for files of `owners`.
    pub fn open(path: &Path, owners: Arc<[u32]>) -> std::io::Result<Self> {
        let folder = rustix::fs::open(path, FOLDER, Mode::empty())?;
        Ok(Self { folder, owners })
    }

    /// The folder `path`, whose parent only the system writes, only to look at what is in it: none of its files is opened.
    pub(crate) fn to_look(path: &Path) -> std::io::Result<Self> {
        Self::open(path, Arc::from([]))
    }

    /// Give `visit` every name in it, until it says no more: who fills the folder decides how many there are.
    pub fn each(&self, visit: &mut dyn FnMut(Named) -> bool) -> std::io::Result<()> {
        for entry in Dir::read_from(&self.folder)? {
            let entry = entry?;
            let name = entry.file_name().to_bytes();
            if matches!(name, b"." | b"..") {
                continue;
            }
            let found = match statat(&self.folder, entry.file_name(), AtFlags::SYMLINK_NOFOLLOW) {
                // It went away meanwhile: a folder of a module that runs changes.
                Err(Errno::NOENT) => continue,
                found => found?,
            };
            let kind = match FileType::from_raw_mode(found.st_mode) {
                FileType::Directory => NameKind::Folder,
                FileType::RegularFile => NameKind::File,
                _ => NameKind::Other,
            };
            let goes_on = visit(Named {
                name: OsString::from_vec(name.to_vec()),
                kind,
                bytes: u64::try_from(found.st_size).unwrap_or_default(),
            });
            if !goes_on {
                break;
            }
        }
        Ok(())
    }

    /// Open the folder `name` of it, and nothing that has its name but is none.
    pub fn folder(&self, name: &OsStr) -> std::io::Result<Self> {
        let folder = match openat(&self.folder, name.as_bytes(), FOLDER, Mode::empty()) {
            // The system has two words for a link.
            Err(Errno::LOOP) => Err(Errno::NOTDIR),
            folder => folder,
        }?;
        Ok(Self {
            folder,
            owners: self.owners.clone(),
        })
    }

    /// Open the regular file `name` of it: one with a single name, of an account that may write here.
    pub fn file(&self, name: &OsStr) -> std::io::Result<OpenFile> {
        // Neither a link is followed nor the other end of a pipe waited for.
        let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::RDONLY | OFlags::CLOEXEC;
        let file = File::from(openat(&self.folder, name.as_bytes(), flags, Mode::empty())?);
        let found = file.metadata()?;
        // A second name may be that of a file of another place. An account that takes a name away before this look
        // leaves one, but the file keeps the owner of whoever made it. Without a name, it was replaced meanwhile.
        let is_of_the_folder = found.nlink() <= 1 && self.owners.contains(&found.uid());
        if found.is_file() && is_of_the_folder {
            OpenFile::new(file)
        } else {
            Err(ErrorKind::InvalidData.into())
        }
    }

    /// Give it to the account of `given`.
    fn give(&self, given: Given) -> std::io::Result<()> {
        let (user, group) = (Uid::from_raw(given.user), Gid::from_raw(given.group));
        fchown(&self.folder, Some(user), Some(group))?;
        Ok(fchmod(&self.folder, Mode::from_raw_mode(given.modes().0))?)
    }

    /// Give the file `name` of it, which has to be one that a reading takes, to the account of `given`.
    fn give_file(&self, name: &OsStr, given: Given) -> std::io::Result<()> {
        let file = self.file(name)?;
        std::os::unix::fs::fchown(file.as_file(), Some(given.user), Some(given.group))?;
        Ok(fchmod(file.as_file(), Mode::from_raw_mode(given.modes().1))?)
    }

    /// The names of its folders, once its files are given as `given` says. What is neither is refused.
    fn give_files(&self, account: Given) -> std::io::Result<Vec<OsString>> {
        let mut names = Vec::new();
        self.each(&mut |named| {
            names.push(named);
            true
        })?;
        let mut folders = Vec::new();
        for Named { name, kind, .. } in names {
            match kind {
                NameKind::Folder => folders.push(name),
                NameKind::File => self.give_file(&name, account)?,
                NameKind::Other => return Err(ErrorKind::InvalidData.into()),
            }
        }
        Ok(folders)
    }
}

/// To whom what is in a folder is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Given {
    /// The account that owns it.
    pub user: u32,
    /// The group.
    pub group: u32,
    /// Whether the group reads it, as in a place that another module reads (DLV-6.8).
    pub is_read: bool,
}

impl Given {
    /// The mode of a folder, and that of a file. What is made in a folder that a group reads is of that group too.
    const fn modes(self) -> (u32, u32) {
        if self.is_read { (0o2750, 0o640) } else { (0o700, 0o600) }
    }
}

/// Give everything in the folder `path`, which the system made and closed, as `account` says: what is inside first, so
/// that the account never opens a folder in which there is still something to give. What a reading refuses is refused: a
/// link, a second name, or a file of another account than the system.
pub fn give_folder(path: &Path, account: Given) -> std::io::Result<()> {
    let top = OpenFolder::open(path, Arc::from([SYSTEM]))?;
    let inside = top.give_files(account)?;
    let mut levels = vec![(top, inside)];
    while let Some((folder, names)) = levels.last_mut() {
        if let Some(name) = names.pop() {
            let inner = folder.folder(&name)?;
            let inside = inner.give_files(account)?;
            levels.push((inner, inside));
        } else {
            // The first one is given by who closed it.
            let given = levels.pop().filter(|_| !levels.is_empty());
            given.map_or(Ok(()), |(folder, _)| folder.give(account))?;
        }
    }
    Ok(())
}

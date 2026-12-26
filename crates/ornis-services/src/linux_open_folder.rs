//! A folder of Linux held open. Everything in it is opened from it by one name, and never by a path: who fills it may put
//! another thing at that name at any moment, and what is open is what is looked at and read.

use crate::open_folder::NameKind;
use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, fstat, openat, statat};
use rustix::io::Errno;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::ErrorKind;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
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

    /// Every name in it, and what it is.
    pub fn names(&self) -> std::io::Result<Vec<(OsString, NameKind)>> {
        let mut names = Vec::new();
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
            names.push((OsString::from_vec(name.to_vec()), kind));
        }
        Ok(names)
    }

    /// Open the folder `name` of it, and nothing that has its name but is none.
    pub fn folder(&self, name: &OsStr) -> std::io::Result<Self> {
        let folder = openat(&self.folder, name.as_bytes(), FOLDER, Mode::empty())?;
        Ok(Self {
            folder,
            owners: self.owners.clone(),
        })
    }

    /// Open the regular file `name` of it, with its size: one with a single name, of an account that may write here.
    pub fn file(&self, name: &OsStr) -> std::io::Result<(File, u64)> {
        // Neither a link is followed nor the other end of a pipe waited for.
        let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::RDONLY | OFlags::CLOEXEC;
        let file = openat(&self.folder, name.as_bytes(), flags, Mode::empty())?;
        let found = fstat(&file)?;
        let is_regular = FileType::from_raw_mode(found.st_mode) == FileType::RegularFile;
        // A second name may be that of a file of another place. An account that takes a name away before this look
        // leaves one, but the file keeps the owner of whoever made it. Without a name, it was replaced meanwhile.
        let is_of_the_folder = found.st_nlink <= 1 && self.owners.contains(&found.st_uid);
        let bytes = u64::try_from(found.st_size).ok();
        let bytes = bytes.filter(|_| is_regular && is_of_the_folder);
        Ok((File::from(file), bytes.ok_or(ErrorKind::InvalidData)?))
    }
}

/// Give the open `folder` and everything in it, which the system made, to `user` and `group`: what is inside first, so
/// that the account never opens a folder in which there is still something to give.
pub fn give_folder(path: &Path, user: u32, group: u32) -> std::io::Result<()> {
    let level = OpenFolder::open(path, Arc::from([0]))?;
    give_inside(&level, (user, group))
}

fn give_inside(level: &OpenFolder, account: (u32, u32)) -> std::io::Result<()> {
    use rustix::fs::{Gid, Uid, fchown};
    let (user, group) = (Some(Uid::from_raw(account.0)), Some(Gid::from_raw(account.1)));
    for (name, kind) in level.names()? {
        if kind == NameKind::Folder {
            let folder = level.folder(&name)?;
            give_inside(&folder, account)?;
            fchown(&folder.folder, user, group)?;
        } else {
            let file = openat(
                &level.folder,
                name.as_bytes(),
                OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC,
                Mode::empty(),
            )?;
            fchown(&file, user, group)?;
        }
    }
    Ok(())
}

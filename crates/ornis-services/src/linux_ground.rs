//! The folders and the secret files of Linux (PRC-5.4, PRC-5.9).

use crate::error::SystemError;
use crate::ground::Ground;
use crate::linux_files::{replace_with, sync_names};
use crate::systemd::{account, group};
use ornis_module::{Folder, Purpose, ServiceName};
use rustix::fs::{AtFlags, Gid, Mode, OFlags, Uid, fchmod, fchown, mkdirat, openat, statat};
use std::fs::Permissions;
use std::io::ErrorKind;
use std::os::fd::OwnedFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, fchown as give_file, lchown};
use std::path::{Component, Path};

/// The system: `root`.
const SYSTEM: u32 = 0;
/// The bits of a mode with which another account writes in a folder.
const OTHERS_WRITE: u32 = 0o022;
/// Only its account reads a secret, and not even it writes one (SEC-2.1).
const SECRET_MODE: u32 = 0o400;

/// The folders of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxGround;

/// The owner, the group and the mode of `folder`.
fn rights(folder: &Folder) -> Result<(u32, u32, u32), SystemError> {
    let own = || account(folder.owner.service().as_str());
    // A folder with the bit 2000 gives its group to what is made in it.
    Ok(match &folder.purpose {
        Purpose::Shared | Purpose::Programs => (SYSTEM, SYSTEM, 0o755),
        // Nobody lists it, but whoever knows the name of a file may know whether it exists (PRC-5.5).
        Purpose::Private => (SYSTEM, SYSTEM, 0o711),
        Purpose::OwnState => (own()?.0, own()?.1, 0o700),
        Purpose::Staging => (SYSTEM, own()?.1, 0o770),
        Purpose::Places(is_read) => (SYSTEM, own()?.1, if *is_read { 0o751 } else { 0o750 }),
        Purpose::Place(None) | Purpose::Exchange => (own()?.0, own()?.1, 0o700),
        Purpose::Place(Some(readers)) => (own()?.0, group(readers)?, 0o2750),
        Purpose::Secrets => (SYSTEM, own()?.1, 0o750),
        // The unit of a module opens its configuration only to be read, unless it is a place.
        Purpose::Configuration | Purpose::Logs => (SYSTEM, own()?.1, 0o2770),
    })
}

/// Whether `path` is a folder of the system that no other account writes, or does not exist.
fn is_of_the_system(path: &Path) -> Result<bool, SystemError> {
    match std::fs::symlink_metadata(path) {
        Ok(found) => Ok(found.is_dir() && found.uid() == SYSTEM && found.mode() & OTHERS_WRITE == 0),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

/// Make `folder`, whose parent is of the system, so that nobody replaces it meanwhile.
fn make(folder: &Folder) -> Result<(), SystemError> {
    let (path, taken) = (&folder.path, || SystemError::Taken(folder.path.clone()));
    let parent = path.parent().ok_or_else(taken)?;
    if !parent.exists() {
        // The folders of the system that hold the first ones, such as `/opt`.
        std::fs::DirBuilder::new().recursive(true).mode(0o755).create(parent)?;
    }
    if !is_of_the_system(parent)? {
        return Err(SystemError::Taken(parent.to_owned()));
    }
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error.into()),
        _ => {}
    }
    if !std::fs::symlink_metadata(path)?.is_dir() {
        return Err(taken());
    }
    let (user, group, mode) = rights(folder)?;
    lchown(path, Some(user), Some(group))?;
    std::fs::set_permissions(path, Permissions::from_mode(mode))?;
    sync_names(parent)
}

impl Ground for LinuxGround {
    fn check(&self, folders: &[Folder]) -> Result<(), SystemError> {
        for folder in folders {
            if !is_of_the_system(&folder.path)? {
                return Err(SystemError::Taken(folder.path.clone()));
            }
        }
        Ok(())
    }

    fn make(&self, folders: &[Folder]) -> Result<(), SystemError> {
        folders.iter().try_for_each(make)
    }

    fn remove(&self, folders: &[Folder]) -> Result<(), SystemError> {
        for folder in folders.iter().rev() {
            match std::fs::remove_dir_all(&folder.path) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
                Err(_) => {}
                Ok(()) => folder.path.parent().map_or(Ok(()), sync_names)?,
            }
        }
        Ok(())
    }

    fn write_secret(&self, folder: &Folder, name: &str, bytes: &[u8]) -> Result<(), SystemError> {
        let (user, group) = account(folder.owner.service().as_str())?;
        replace_with(&folder.path.join(name), bytes, SECRET_MODE, |file| {
            give_file(file, Some(user), Some(group))
        })
    }

    fn has_secret(&self, path: &Path) -> Result<bool, SystemError> {
        match std::fs::symlink_metadata(path) {
            Ok(found) => Ok(found.is_file()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn make_inside(&self, chosen: &Path, name: &str) -> Result<(), SystemError> {
        let refused = || SystemError::Taken(chosen.to_owned());
        let (user, group) = account(ServiceName::ornis().as_str())?;
        let (user, group) = (Uid::from_raw(user), Gid::from_raw(group));
        let folder = open_without_links(chosen).ok_or_else(refused)?;
        let mode = Mode::from_raw_mode(0o700);
        match mkdirat(&folder, name, mode) {
            Ok(()) => {
                // The person of the folder could replace the new one: it is taken only as it is.
                let made = open_folder(&folder, name).ok_or_else(refused)?;
                let empty_of_the_system = rustix::fs::fstat(&made).is_ok_and(|found| found.st_uid == SYSTEM);
                if !empty_of_the_system {
                    return Err(refused());
                }
                fchown(&made, Some(user), Some(group))
                    .map_err(|error| SystemError::from(std::io::Error::from(error)))?;
                fchmod(&made, mode).map_err(|error| SystemError::from(std::io::Error::from(error)))
            }
            // Made at an earlier time, for the same account.
            Err(rustix::io::Errno::EXIST) => {
                let found = statat(&folder, name, AtFlags::SYMLINK_NOFOLLOW);
                let own = found.is_ok_and(|found| {
                    rustix::fs::FileType::from_raw_mode(found.st_mode).is_dir() && found.st_uid == user.as_raw()
                });
                if own { Ok(()) } else { Err(refused()) }
            }
            Err(error) => Err(std::io::Error::from(error).into()),
        }
    }
}

/// Open the folder `name` of `folder`, unless it is a link.
fn open_folder(folder: &OwnedFd, name: impl rustix::path::Arg) -> Option<OwnedFd> {
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC;
    openat(folder, name, flags, Mode::empty()).ok()
}

/// Open the absolute folder `path` one name after the other, so that no part of it is a link, not
/// even one put there meanwhile.
fn open_without_links(path: &Path) -> Option<OwnedFd> {
    let mut parts = path.components();
    (parts.next()? == Component::RootDir).then_some(())?;
    let root = OwnedFd::from(std::fs::File::open("/").ok()?);
    parts.try_fold(root, |folder, part| match part {
        Component::Normal(name) => open_folder(&folder, name),
        _ => None,
    })
}

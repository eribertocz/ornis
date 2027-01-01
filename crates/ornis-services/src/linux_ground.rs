//! The folders and the secret files of Linux (PRC-5.4, PRC-5.9).

use crate::error::SystemError;
use crate::foreign::holds_another;
use crate::ground::{Ground, Inside};
use crate::linux_files::{forget_beside, put_in_place, sync_names, write_beside};
use crate::linux_removal::remove_tree;
use crate::systemd::{LAST_SERVICE_ACCOUNT, account, group};
use ornis_module::{Folder, Purpose};
use rustix::fs::{Gid, Mode, OFlags, Uid, fchmod, fchown};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, fchown as give_file};
use std::path::Path;

/// The system: `root`.
pub(crate) const SYSTEM: u32 = 0;
/// The bits of a mode with which another account writes in a folder.
const OTHERS_WRITE: u32 = GROUP_WRITES | EVERYBODY_WRITES;
/// The bit with which its group does.
pub(crate) const GROUP_WRITES: u32 = 0o020;
/// The bit with which everybody does.
pub(crate) const EVERYBODY_WRITES: u32 = 0o002;
/// Only its account reads a secret, and not even it writes one (SEC-2.1).
const SECRET_MODE: u32 = 0o400;
/// Only its account reads and writes what it keeps itself.
const OWN_MODE: u32 = 0o600;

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
        Purpose::Place(None) | Purpose::Exchange | Purpose::OwnSecrets => (own()?.0, own()?.1, 0o700),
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

/// Whether `path`, a folder above those of the installation, is of the system. A group of the system may
/// write in it, as in the `/var/log` of some distributions, but never everybody.
fn may_hold_ours(path: &Path) -> std::io::Result<bool> {
    let found = std::fs::symlink_metadata(path)?;
    let group_writes = found.mode() & GROUP_WRITES != 0;
    let is_right = found.mode() & EVERYBODY_WRITES == 0 && (!group_writes || found.gid() <= LAST_SERVICE_ACCOUNT);
    Ok(found.is_dir() && found.uid() == SYSTEM && is_right)
}

/// Make `folder`, whose parent is of the system, so that nobody replaces it meanwhile.
fn make(folder: &Folder) -> Result<(), SystemError> {
    let (path, taken) = (&folder.path, || SystemError::Taken(folder.path.clone()));
    let parent = path.parent().ok_or_else(taken)?;
    if !parent.exists() {
        // The folders of the system that hold the first ones, such as `/opt`.
        std::fs::DirBuilder::new().recursive(true).mode(0o755).create(parent)?;
    }
    let is_first = matches!(folder.purpose, Purpose::Shared | Purpose::Programs);
    if !(is_first && may_hold_ours(parent)? || is_of_the_system(parent)?) {
        return Err(SystemError::Taken(parent.to_owned()));
    }
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error.into()),
        _ => {}
    }
    // What is open now is what is given: a link in its place is not opened.
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let made = rustix::fs::open(path, flags, Mode::empty()).map_err(|_| taken())?;
    let (user, group, mode) = rights(folder)?;
    let (user, group) = (Uid::from_raw(user), Gid::from_raw(group));
    fchown(&made, Some(user), Some(group)).map_err(std::io::Error::from)?;
    fchmod(&made, Mode::from_raw_mode(mode)).map_err(std::io::Error::from)?;
    sync_names(parent)
}

impl Ground for LinuxGround {
    fn check(&self, folders: &[Folder]) -> Result<(), SystemError> {
        for folder in folders {
            if !is_of_the_system(&folder.path)? || holds_another(&folder.path, folders)? {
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
            if remove_tree(&folder.path)? {
                folder.path.parent().map_or(Ok(()), sync_names)?;
            }
        }
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), SystemError> {
        // Only the system writes in the folder of both, and an empty one that has the name would be replaced.
        if self.has_folder(to)? {
            return Err(SystemError::Taken(to.to_owned()));
        }
        std::fs::rename(from, to)?;
        to.parent().map_or(Ok(()), sync_names)
    }

    fn has_folder(&self, path: &Path) -> Result<bool, SystemError> {
        match std::fs::symlink_metadata(path) {
            Ok(found) => Ok(found.is_dir()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn bytes_in(&self, path: &Path) -> Result<u64, SystemError> {
        Ok(crate::open_folder::bytes_in(path)?)
    }

    fn remove_secret(&self, folder: &Folder, name: &str) -> Result<(), SystemError> {
        match std::fs::remove_file(folder.path.join(name)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => sync_names(&folder.path),
        }
    }

    fn write_secrets(&self, folder: &Folder, files: &[(&str, &[u8])]) -> Result<(), SystemError> {
        let (user, group) = account(folder.owner.service().as_str())?;
        let place = |name: &str| folder.path.join(name);
        let mode = if folder.purpose == Purpose::Secrets {
            SECRET_MODE
        } else {
            OWN_MODE
        };
        let written = files.iter().try_for_each(|(name, bytes)| {
            write_beside(&place(name), bytes, mode, |file| {
                give_file(file, Some(user), Some(group))
            })
        });
        if written.is_err() {
            for (name, _) in files {
                let _removed = forget_beside(&place(name));
            }
        }
        written?;
        files.iter().try_for_each(|(name, _)| put_in_place(&place(name)))
    }

    fn has_secret(&self, path: &Path) -> Result<bool, SystemError> {
        match std::fs::symlink_metadata(path) {
            Ok(found) => Ok(found.is_file()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn read_secret(&self, path: &Path) -> Result<Option<Vec<u8>>, SystemError> {
        // Only the system writes in that folder: what is there is a file of its own.
        if self.has_secret(path)? {
            Ok(Some(std::fs::read(path)?))
        } else {
            Ok(None)
        }
    }

    fn make_inside_a_disk(
        &self,
        chosen: &Path,
        inside: &Inside<'_>,
        _may_lack_owners: bool,
    ) -> Result<bool, SystemError> {
        crate::linux_chosen::make_inside(chosen, inside)
    }

    fn was_used(&self, chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
        crate::linux_chosen::was_used(chosen, inside)
    }

    fn let_read_backups(&self, chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
        crate::linux_reading::let_read(chosen, inside)
    }
}

//! A folder inside one that a person chose, on Linux (PRC-5.2, operation 8). The unit of `ornis` finds it
//! by its path at each start, so no account of the installation may ever put something else there.

use crate::error::{SystemError, Unfit};
use crate::ground::Inside;
use crate::linux_ground::{EVERYBODY_WRITES, GROUP_WRITES, SYSTEM};
use crate::linux_mounts::check_disk;
use crate::systemd::{account, group, names};
use ornis_module::{Service, ServiceName};
use rustix::fs::{
    AtFlags, Dir, FileType, Gid, Mode, OFlags, Uid, fchmod, fchown, fgetxattr, fstat, fsync, mkdirat, openat, statat,
    unlinkat,
};
use std::io::Error;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Component, Path, PathBuf};

/// The bit of a folder in which each account moves only what is its own.
const STICKY: u32 = 0o1000;
/// The bits of a mode that say who may do what.
const RIGHTS: u32 = 0o777;
/// The mode of the new folder.
const PRIVATE: u32 = 0o700;

/// The identifiers of the accounts and the groups of an installation.
pub(crate) struct Accounts {
    users: Vec<u32>,
    groups: Vec<u32>,
}

impl Accounts {
    pub fn of(services: &[Service]) -> Result<Self, SystemError> {
        let (accounts, others) = names(services);
        let (mut users, mut groups) = (Vec::new(), Vec::new());
        for name in &accounts {
            let (user, own) = account(name)?;
            users.push(user);
            groups.push(own);
        }
        for name in &others {
            groups.push(group(name)?);
        }
        Ok(Self { users, groups })
    }

    /// Whether one of them owns the open folder, or can replace what is in it. `is_last` says that it is
    /// the chosen one, where the new folder of `ornis` goes: there the sticky bit protects nothing,
    /// because an account may always move what is its own.
    fn can_replace_in(&self, folder: &OwnedFd, is_last: bool) -> bool {
        let Ok(found) = fstat(folder) else {
            return true;
        };
        let everybody = found.st_mode & EVERYBODY_WRITES != 0 && (is_last || found.st_mode & STICKY == 0);
        // With a list of its own, the bit of the group is the most that any account of the list has.
        let has_a_list = fgetxattr(folder, "system.posix_acl_access", &mut [0u8; 0][..]).is_ok();
        let group = found.st_mode & GROUP_WRITES != 0 && (has_a_list || self.groups.contains(&found.st_gid));
        self.users.contains(&found.st_uid) || everybody || group
    }
}

/// Open the folder `name` of `folder`, unless it is a link.
pub(crate) fn open_folder(folder: &OwnedFd, name: impl rustix::path::Arg) -> Option<OwnedFd> {
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC;
    openat(folder, name, flags, Mode::empty()).ok()
}

/// Open the absolute folder `path` one name after the other, so that no part of it is a link, not even
/// one put there meanwhile, and none is of `accounts`.
fn open_chosen(path: &Path, accounts: &Accounts) -> Option<OwnedFd> {
    let mut parts = path.components();
    (parts.next()? == Component::RootDir).then_some(())?;
    let mut folder = OwnedFd::from(std::fs::File::open("/").ok()?);
    let mut parts = parts.peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return None;
        };
        folder = open_folder(&folder, name)?;
        if accounts.can_replace_in(&folder, parts.peek().is_none()) {
            return None;
        }
    }
    Some(folder)
}

/// Open the folder `chosen`, when it may be chosen by the path that the system gives for it.
pub(crate) fn open_checked(chosen: &Path, inside: &Inside<'_>, accounts: &Accounts) -> Result<OwnedFd, SystemError> {
    let refused = || SystemError::Taken(chosen.to_owned());
    let folder = open_chosen(chosen, accounts).ok_or_else(refused)?;
    let opened = path_of(&folder)?;
    (inside.may_be_chosen)(&opened).then_some(folder).ok_or_else(refused)
}

/// The path that the system gives for the open `folder`.
fn path_of(folder: &OwnedFd) -> Result<PathBuf, Error> {
    std::fs::read_link(format!("/proc/self/fd/{}", folder.as_raw_fd()))
}

/// The name of the file with which [`keeps_owners`] tries.
const TRIED: &str = ".ornis-owner";

/// Whether the disk of the open `folder` keeps who owns a file, whatever its kind: one that is given to `user`, and then to
/// the system, is each time of that account when it is looked at again.
fn keeps_owners(folder: &OwnedFd, user: u32) -> Result<bool, Error> {
    let forget = || match unlinkat(folder, TRIED, AtFlags::empty()) {
        Err(rustix::io::Errno::NOENT) => Ok(()),
        removed => removed.map_err(Error::from),
    };
    // One that a cut left.
    forget()?;
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC;
    let file = openat(folder, TRIED, flags, Mode::RUSR | Mode::WUSR).map_err(Error::from)?;
    let is_kept = [user, SYSTEM].into_iter().all(|account| {
        let given = fchown(&file, Some(Uid::from_raw(account)), None).and_then(|()| fsync(&file));
        let found = statat(folder, TRIED, AtFlags::SYMLINK_NOFOLLOW);
        given.is_ok() && found.is_ok_and(|found| found.st_uid == account)
    });
    drop(file);
    forget()?;
    Ok(is_kept)
}

/// Whether nothing is in the open folder, but what [`keeps_owners`] left at a cut.
fn is_empty(folder: &OwnedFd) -> bool {
    let entries = Dir::read_from(folder);
    entries.is_ok_and(|mut entries| {
        entries.all(|entry| {
            entry.is_ok_and(|entry| {
                let name = entry.file_name().to_bytes();
                matches!(name, b"." | b"..") || name == TRIED.as_bytes()
            })
        })
    })
}

/// Whether `ornis` used the folder `inside` of `chosen`: see [`Ground::was_used`](crate::Ground::was_used).
pub(crate) fn was_used(chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
    let folder = open_checked(chosen, inside, &Accounts::of(inside.services)?)?;
    let Some(found) = open_folder(&folder, inside.name) else {
        return Ok(false);
    };
    let is_file = |name| {
        let file = statat(&found, name, AtFlags::SYMLINK_NOFOLLOW);
        file.is_ok_and(|file| FileType::from_raw_mode(file.st_mode) == FileType::RegularFile)
    };
    Ok(inside.first_file().is_none_or(is_file))
}

/// Make the folder `inside` in `chosen`: see [`Ground::make_inside_a_disk`](crate::Ground::make_inside_a_disk).
pub(crate) fn make_inside(chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
    let refused = || SystemError::Taken(chosen.to_owned());
    let accounts = Accounts::of(inside.services)?;
    let (user, group) = account(ServiceName::ornis().as_str())?;
    let folder = open_checked(chosen, inside, &accounts)?;
    check_disk(&folder, &path_of(&folder)?)?;
    match mkdirat(&folder, inside.name, Mode::from_raw_mode(PRIVATE)) {
        Ok(()) | Err(rustix::io::Errno::EXIST) => {}
        Err(error) => return Err(Error::from(error).into()),
    }
    // The person of the chosen folder may have put something else there meanwhile. One of `ornis` was
    // made at an earlier time; one of the system, closed and empty, is as this makes it, also when a cut
    // stopped it here before; anything else is refused.
    let made = open_folder(&folder, inside.name).ok_or_else(refused)?;
    let found = fstat(&made).map_err(Error::from)?;
    let is_closed = found.st_mode & RIGHTS == PRIVATE;
    // With other rights than those that were asked for, it is of somebody else, or on a disk that keeps none: the trial
    // below says which.
    let may_be_new = found.st_uid == SYSTEM && is_empty(&made);
    if found.st_uid != user && !may_be_new {
        return Err(refused());
    }
    // Also of one that says that it is of `ornis`: on a disk that keeps no owner everything may say so.
    if !keeps_owners(&made, user)? {
        if is_empty(&made) {
            let _removed = unlinkat(&folder, inside.name, AtFlags::REMOVEDIR);
        }
        return Err(SystemError::Unfit(Unfit::NoOwners));
    }
    if found.st_uid == user {
        return Ok(true);
    }
    if !is_closed {
        return Err(refused());
    }
    let give = fchown(&made, Some(Uid::from_raw(user)), Some(Gid::from_raw(group)))
        .and_then(|()| fchmod(&made, Mode::from_raw_mode(PRIVATE)))
        .and_then(|()| fsync(&made))
        .and_then(|()| fsync(&folder));
    give.map_err(Error::from)?;
    Ok(true)
}

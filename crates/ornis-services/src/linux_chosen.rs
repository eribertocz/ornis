//! A folder inside one that a person chose, on Linux (PRC-5.2, operation 8). The unit of `ornis` finds it
//! by its path at each start, so no account of the installation may ever put something else there.

use crate::error::{SystemError, Unfit};
use crate::ground::Inside;
use crate::linux_ground::{EVERYBODY_WRITES, GROUP_WRITES, SYSTEM};
use crate::linux_mounts::check_disk;
use crate::systemd::{account, group, names};
use ornis_module::{Service, ServiceName};
use rustix::fs::{
    AtFlags, Dir, Gid, Mode, OFlags, Uid, fchmod, fchown, fgetxattr, fstat, fsync, mkdirat, openat, unlinkat,
};
use std::io::Error;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Component, Path};

/// The bit of a folder in which each account moves only what is its own.
const STICKY: u32 = 0o1000;
/// The bits of a mode that say who may do what.
const RIGHTS: u32 = 0o777;
/// The mode of the new folder.
const PRIVATE: u32 = 0o700;

/// The identifiers of the accounts and the groups of an installation.
struct Accounts {
    users: Vec<u32>,
    groups: Vec<u32>,
}

impl Accounts {
    fn of(services: &[Service]) -> Result<Self, SystemError> {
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
fn open_folder(folder: &OwnedFd, name: impl rustix::path::Arg) -> Option<OwnedFd> {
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

/// Whether nothing is in the open folder.
fn is_empty(folder: &OwnedFd) -> bool {
    let entries = Dir::read_from(folder);
    entries.is_ok_and(|mut entries| {
        entries.all(|entry| entry.is_ok_and(|entry| matches!(entry.file_name().to_bytes(), b"." | b"..")))
    })
}

/// Make the folder `inside` in `chosen`: see [`Ground::make_inside_a_disk`](crate::Ground::make_inside_a_disk).
pub(crate) fn make_inside(chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
    let refused = || SystemError::Taken(chosen.to_owned());
    let accounts = Accounts::of(inside.services)?;
    let (user, group) = account(ServiceName::ornis().as_str())?;
    let folder = open_chosen(chosen, &accounts).ok_or_else(refused)?;
    let opened = std::fs::read_link(format!("/proc/self/fd/{}", folder.as_raw_fd()))?;
    if !(inside.may_be_chosen)(&opened) {
        return Err(refused());
    }
    check_disk(&folder, &opened)?;
    match mkdirat(&folder, inside.name, Mode::from_raw_mode(PRIVATE)) {
        Ok(()) | Err(rustix::io::Errno::EXIST) => {}
        Err(error) => return Err(Error::from(error).into()),
    }
    // The person of the chosen folder may have put something else there meanwhile. One of `ornis` was
    // made at an earlier time; one of the system, closed and empty, is as this makes it, also when a cut
    // stopped it here before; anything else is refused.
    let made = open_folder(&folder, inside.name).ok_or_else(refused)?;
    let found = fstat(&made).map_err(Error::from)?;
    if found.st_uid == user {
        return Ok(true);
    }
    if found.st_uid != SYSTEM || found.st_mode & RIGHTS != PRIVATE || !is_empty(&made) {
        return Err(refused());
    }
    let given = fchown(&made, Some(Uid::from_raw(user)), Some(Gid::from_raw(group)));
    let is_given = given.is_ok() && fstat(&made).is_ok_and(|found| found.st_uid == user);
    if !is_given {
        // Another file system that keeps no owner, or that refuses this one: it is empty, and goes.
        let _removed = unlinkat(&folder, inside.name, AtFlags::REMOVEDIR);
        return Err(SystemError::Unfit(Unfit::NoOwners));
    }
    let give = given
        .and_then(|()| fchmod(&made, Mode::from_raw_mode(PRIVATE)))
        .and_then(|()| fsync(&made))
        .and_then(|()| fsync(&folder));
    give.map_err(Error::from)?;
    Ok(true)
}

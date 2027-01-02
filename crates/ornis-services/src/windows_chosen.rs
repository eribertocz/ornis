//! A folder inside one that a person chose, on Windows (PRC-5.2, operation 8). Every folder of the path is
//! held open meanwhile, so that none is replaced, and the rights are given to the open folder.

use crate::chosen::is_a_backup;
use crate::error::{SystemError, Unfit};
use crate::ground::Inside;
use crate::windows_ground::SYSTEM;
use crate::windows_services::account;
use ornis_module::{Service, ServiceName};
use ornis_windows::{Allowed, PinnedFile, PinnedFolder, is_in_a_local_disk, lets, own_sid, sid_of_account};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Every service of the computer.
const ALL_SERVICES: &str = "S-1-5-80-0";
/// To write a file in a folder, and to make another one in it (`FILE_ADD_FILE | FILE_ADD_SUBDIRECTORY`).
const WRITE: u32 = 0x6;

/// Hold open every folder of `chosen`, from the start of the disk on. None is a link, and none is of
/// `accounts` nor names one of them in its list.
fn pin(chosen: &Path, accounts: &[String]) -> Option<Vec<PinnedFolder>> {
    let mut parts: Vec<&Path> = chosen.ancestors().collect();
    parts.reverse();
    let mut pinned = Vec::new();
    for part in parts {
        let folder = PinnedFolder::open(part, false).ok()?;
        if !folder.disk_format().ok()?.keeps_owners {
            // There it has no owner that says anything, and [`check_disk`] decides about the disk.
            pinned.push(folder);
            continue;
        }
        let (owner, list) = folder.owner_and_list().ok()?;
        if accounts
            .iter()
            .any(|account| owner == *account || list.contains(&format!(";{account})")))
        {
            return None;
        }
        pinned.push(folder);
    }
    Some(pinned)
}

/// Whether the disk of `folder` keeps who owns each file. One that does not is refused, but for what `may_lack_owners` on a
/// disk whose files have no such small limit as those of FAT32.
fn check_disk(folder: &PinnedFolder, may_lack_owners: bool) -> Result<bool, SystemError> {
    let format = folder.disk_format()?;
    if format.name.to_ascii_uppercase().starts_with("FAT") {
        return Err(SystemError::Unfit(Unfit::Fat32));
    }
    if format.keeps_owners || (may_lack_owners && format.name.eq_ignore_ascii_case("exFAT")) {
        Ok(format.keeps_owners)
    } else {
        Err(SystemError::Unfit(Unfit::NoOwners))
    }
}

/// The accounts of `services`, and that of every service.
fn accounts_of(services: &[Service]) -> Result<Vec<String>, SystemError> {
    let mut accounts = vec![ALL_SERVICES.to_owned()];
    for service in services.iter().filter(|service| !service.role.is_of_the_system()) {
        accounts.push(sid_of_account(&account(&service.name))?);
    }
    Ok(accounts)
}

/// Hold open every folder of `chosen`, when it may be chosen by the path that the system gives for it, which comes with them.
fn pin_checked(chosen: &Path, inside: &Inside<'_>) -> Result<(Vec<PinnedFolder>, PathBuf), SystemError> {
    let refused = || SystemError::Taken(chosen.to_owned());
    if !is_in_a_local_disk(chosen) {
        return Err(refused());
    }
    let pinned = pin(chosen, &accounts_of(inside.services)?).ok_or_else(refused)?;
    let real = pinned.last().ok_or_else(refused)?.path()?;
    if (inside.may_be_chosen)(&real) {
        Ok((pinned, real))
    } else {
        Err(refused())
    }
}

/// Let `ornis` read the folder `inside` of `chosen`: see [`Ground::let_read_backups`](crate::Ground::let_read_backups).
pub(crate) fn let_read(chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
    let (_pinned, real) = pin_checked(chosen, inside)?;
    let found = match PinnedFolder::open(&chosen.join(inside.name), false) {
        Ok(found) => found,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    if found.path()? != real.join(inside.name) {
        return Ok(false);
    }
    if !found.disk_format()?.keeps_owners {
        // There everybody reads everything.
        return Ok(true);
    }
    let ornis = account(&ServiceName::ornis());
    for entry in std::fs::read_dir(chosen.join(inside.name))? {
        let name = entry?.file_name();
        // A link, a folder, and a file that has another name too are never given.
        if name.to_str().is_some_and(is_a_backup)
            && let Ok(file) = PinnedFile::open(&chosen.join(inside.name).join(&name))
        {
            // One that does not take it, as on a disk that is only read, does not keep the others from it, and `ornis` tries to read it
            // all the same.
            let _given = file.let_read(&ornis);
        }
    }
    // It is the same folder: nobody puts another one in its place while `found` is open.
    let _given = PinnedFolder::open(&chosen.join(inside.name), true).and_then(|folder| folder.let_list(&ornis));
    Ok(true)
}

/// Whether `ornis` used the folder `inside` of `chosen`: see [`Ground::was_used`](crate::Ground::was_used).
pub(crate) fn was_used(chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
    let (_pinned, real) = pin_checked(chosen, inside)?;
    let Ok(found) = PinnedFolder::open(&chosen.join(inside.name), false) else {
        return Ok(false);
    };
    if found.path()? != real.join(inside.name) {
        return Ok(false);
    }
    let is_file = |name| {
        let file = std::fs::symlink_metadata(chosen.join(inside.name).join(name));
        file.is_ok_and(|file| file.is_file())
    };
    Ok(inside.first_file().is_none_or(is_file))
}

/// Make the folder `inside` in `chosen`: see [`Ground::make_inside_a_disk`](crate::Ground::make_inside_a_disk).
pub(crate) fn make_inside(chosen: &Path, inside: &Inside<'_>, may_lack_owners: bool) -> Result<bool, SystemError> {
    let refused = || SystemError::Taken(chosen.to_owned());
    let (pinned, real) = pin_checked(chosen, inside)?;
    let last = pinned.last().ok_or_else(refused)?;
    let keeps_owners = check_disk(last, may_lack_owners)?;
    let is_new = match std::fs::create_dir(chosen.join(inside.name)) {
        Ok(()) => true,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
        Err(error) => return Err(error.into()),
    };
    // The person of the chosen folder may have put something else there meanwhile, or turned the chosen
    // folder itself, while it was empty, into a link: what is open now says where it is and whose.
    let made = PinnedFolder::open(&chosen.join(inside.name), keeps_owners).map_err(|_| refused())?;
    if !keeps_owners {
        // It has no rights of its own, and nobody can say who made it.
        let is_there = made.path()? == real.join(inside.name);
        return is_there.then_some(false).ok_or_else(refused);
    }
    let (owner, list) = made.owner_and_list()?;
    let own = own_sid()?;
    let is_ours = SYSTEM.contains(&owner.as_str()) || is_new && owner == own;
    if !is_ours || made.path()? != real.join(inside.name) {
        return Err(refused());
    }
    let ornis = account(&ServiceName::ornis());
    if lets(&list, &sid_of_account(&ornis)?, WRITE) {
        // Made at an earlier time.
        return Ok(true);
    }
    if std::fs::read_dir(chosen.join(inside.name))?.next().is_some() {
        return Err(refused());
    }
    made.allow(&[(&ornis, Allowed::Write)])?;
    Ok(true)
}

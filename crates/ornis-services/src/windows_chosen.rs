//! A folder inside one that a person chose, on Windows (PRC-5.2, operation 8). Every folder of the path is
//! held open meanwhile, so that none is replaced, and the rights are given to the open folder.

use crate::error::SystemError;
use crate::ground::Inside;
use crate::windows_ground::SYSTEM;
use crate::windows_services::account;
use ornis_module::ServiceName;
use ornis_windows::{Allowed, PinnedFolder, is_in_a_local_disk, own_sid, sid_of_account};
use std::io::ErrorKind;
use std::path::Path;

/// Every service of the computer.
const ALL_SERVICES: &str = "S-1-5-80-0";

/// Hold open every folder of `chosen`, from the start of the disk on. None is a link, and none is of
/// `accounts` nor names one of them in its list.
fn pin(chosen: &Path, accounts: &[String]) -> Option<Vec<PinnedFolder>> {
    let mut parts: Vec<&Path> = chosen.ancestors().collect();
    parts.reverse();
    let mut pinned = Vec::new();
    for part in parts {
        let folder = PinnedFolder::open(part, false).ok()?;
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

/// Make the folder `inside` in `chosen`: see [`Ground::make_inside`](crate::Ground::make_inside).
pub(crate) fn make_inside(chosen: &Path, inside: &Inside<'_>) -> Result<(), SystemError> {
    let refused = || SystemError::Taken(chosen.to_owned());
    if !is_in_a_local_disk(chosen) {
        return Err(refused());
    }
    let mut accounts = vec![ALL_SERVICES.to_owned()];
    for service in inside
        .services
        .iter()
        .filter(|service| !service.role.is_of_the_system())
    {
        accounts.push(sid_of_account(&account(&service.name))?);
    }
    let pinned = pin(chosen, &accounts).ok_or_else(refused)?;
    let real = pinned.last().ok_or_else(refused)?.path()?;
    if !(inside.may_be_chosen)(&real) {
        return Err(refused());
    }
    let is_new = match std::fs::create_dir(chosen.join(inside.name)) {
        Ok(()) => true,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
        Err(error) => return Err(error.into()),
    };
    // The person of the chosen folder may have put something else there meanwhile, or turned the chosen
    // folder itself, while it was empty, into a link: what is open now says where it is and whose.
    let made = PinnedFolder::open(&chosen.join(inside.name), true).map_err(|_| refused())?;
    let (owner, list) = made.owner_and_list()?;
    let own = own_sid()?;
    let is_ours = SYSTEM.contains(&owner.as_str()) || is_new && owner == own;
    if !is_ours || made.path()? != real.join(inside.name) {
        return Err(refused());
    }
    let ornis = account(&ServiceName::ornis());
    if list.contains(&format!(";{})", sid_of_account(&ornis)?)) {
        // Made at an earlier time.
        return Ok(());
    }
    if std::fs::read_dir(chosen.join(inside.name))?.next().is_some() {
        return Err(refused());
    }
    Ok(made.allow(&[(&ornis, Allowed::Write)])?)
}

//! The folders and the secret files of Windows (PRC-5.4, PRC-5.9).

use crate::error::SystemError;
use crate::foreign::holds_another;
use crate::ground::{Ground, Inside};
use crate::windows_services::account;
use ornis_module::{Folder, Purpose, ServiceName};
use ornis_windows::{Allowed, allow, give_to_the_system, owner_of, remove_tree, rename_durably};
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::os::windows::fs::{FileTypeExt, MetadataExt};
use std::path::Path;

/// The owners that are the system: SYSTEM, its administrators, and the account that installs its
/// parts.
pub(crate) const SYSTEM: [&str; 3] = [
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];
/// The attribute of a link, of any kind (`FILE_ATTRIBUTE_REPARSE_POINT`).
const LINK: u32 = 0x400;

/// How many things are deleted in one folder before it is a failure.
const MOST: usize = 5_000_000;

/// The folders of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsGround;

/// Whether `path` is a folder and no link of any kind.
fn is_folder(path: &Path) -> std::io::Result<bool> {
    let found = std::fs::symlink_metadata(path)?;
    let is_link = found.file_attributes() & LINK != 0 || found.file_type().is_symlink_dir();
    Ok(found.is_dir() && !is_link)
}

/// Whether `path` is a folder of the system and no link, or does not exist (PRC-5.9).
fn is_of_the_system(path: &Path) -> Result<bool, SystemError> {
    match is_folder(path) {
        Ok(true) => Ok(SYSTEM.contains(&owner_of(path)?.as_str())),
        Ok(false) => Ok(false),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

/// Make the folder `path` of the system, unless there is one already, which keeps its owner.
fn make_of_the_system(path: &Path) -> Result<(), SystemError> {
    match std::fs::create_dir(path) {
        // It is of the administrator who installs, when the computer is configured so.
        Ok(()) => Ok(give_to_the_system(path)?),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Who may do what in `folder` besides the system.
fn allowed(folder: &Folder) -> Vec<(String, Allowed)> {
    let every = |services: &[ServiceName], allowed| -> Vec<(String, Allowed)> {
        services.iter().map(|service| (account(service), allowed)).collect()
    };
    let ornis = |allowed| vec![(account(&ServiceName::ornis()), allowed)];
    let own = |allowed| every(&folder.accounts, allowed);
    match &folder.purpose {
        // Whoever knows the path of a folder goes through those above it: they need no entry.
        Purpose::Programs | Purpose::Shared | Purpose::Private | Purpose::Places(_) | Purpose::Secrets => Vec::new(),
        Purpose::OwnState | Purpose::Staging => ornis(Allowed::Write),
        Purpose::Place(_) => [own(Allowed::Write), every(&folder.readers, Allowed::Read)].concat(),
        Purpose::Configuration if folder.accounts == [ServiceName::ornis()] => ornis(Allowed::Write),
        Purpose::Configuration => [
            ornis(Allowed::Write),
            own(if folder.is_written {
                Allowed::Write
            } else {
                Allowed::Read
            }),
        ]
        .concat(),
        Purpose::Logs if folder.accounts == [ServiceName::ornis()] => ornis(Allowed::Write),
        Purpose::Logs => [own(Allowed::Write), ornis(Allowed::Read)].concat(),
        Purpose::Exchange | Purpose::OwnSecrets => own(Allowed::Write),
    }
}

/// Give `path` the entries `accounts`.
fn set(path: &Path, accounts: &[(String, Allowed)]) -> Result<(), SystemError> {
    let accounts: Vec<(&str, Allowed)> = accounts
        .iter()
        .map(|(name, allowed)| (name.as_str(), *allowed))
        .collect();
    Ok(allow(path, &accounts)?)
}

/// Make `folder`. Between its birth and its entries a person could put something in it: each folder
/// below is looked at in its turn.
fn make(folder: &Folder) -> Result<(), SystemError> {
    let path = &folder.path;
    if let Some(parent) = path.parent()
        && !matches!(folder.purpose, Purpose::Programs | Purpose::Shared)
        && !is_of_the_system(parent)?
    {
        return Err(SystemError::Taken(parent.to_owned()));
    }
    make_of_the_system(path)?;
    if !is_of_the_system(path)? {
        return Err(SystemError::Taken(path.clone()));
    }
    if folder.purpose == Purpose::Programs {
        // What the system gives to its own folder of programs is right: all run, none writes.
        return Ok(());
    }
    set(path, &allowed(folder))
}

/// Write the new file `new` in `folder`: a secret for its accounts to read, and any other with the entries of its folder.
fn write_secret(folder: &Folder, new: &Path, bytes: &[u8]) -> Result<(), SystemError> {
    match std::fs::remove_file(new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    // It takes the entries of its folder, which only the system opens, until it has its own.
    let mut file = OpenOptions::new().write(true).create_new(true).open(new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    if folder.purpose != Purpose::Secrets {
        return Ok(());
    }
    let readers = folder.accounts.iter().map(|service| (account(service), Allowed::Read));
    set(new, &readers.collect::<Vec<_>>())
}

impl Ground for WindowsGround {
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
            remove_tree(&folder.path, MOST)?;
        }
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), SystemError> {
        if self.has_folder(to)? {
            return Err(SystemError::Taken(to.to_owned()));
        }
        Ok(rename_durably(from, to)?)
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
            _ => Ok(()),
        }
    }

    fn write_secrets(&self, folder: &Folder, files: &[(&str, &[u8])]) -> Result<(), SystemError> {
        let beside = |name: &str| folder.path.join(format!(".new-{name}"));
        let written = files
            .iter()
            .try_for_each(|(name, bytes)| write_secret(folder, &beside(name), bytes));
        if written.is_err() {
            for (name, _) in files {
                let _removed = std::fs::remove_file(beside(name));
            }
        }
        written?;
        for (name, _) in files {
            rename_durably(&beside(name), &folder.path.join(name))?;
        }
        Ok(())
    }

    fn open_secret(&self, folder: &Folder, name: &str, reader: &ServiceName) -> Result<(), SystemError> {
        let file = folder.path.join(name);
        if !self.has_secret(&file)? {
            return Ok(());
        }
        let readers = folder.accounts.iter().chain([reader]);
        set(
            &file,
            &readers
                .map(|service| (account(service), Allowed::Read))
                .collect::<Vec<_>>(),
        )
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
        may_lack_owners: bool,
    ) -> Result<bool, SystemError> {
        crate::windows_chosen::make_inside(chosen, inside, may_lack_owners)
    }

    fn was_used(&self, chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
        crate::windows_chosen::was_used(chosen, inside)
    }

    fn let_read_backups(&self, chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
        crate::windows_chosen::let_read(chosen, inside)
    }
}

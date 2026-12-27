//! The folders of this computer.

use crate::places::{Filling, LeftOut, Places, Visit};
use crate::walk::Walk;
use ornis_backup::{BackupError, ManifestRoom, Names, copy_wiped};
use ornis_durable::{RoomSource, SystemRoom};
use ornis_module::{Folder, Purpose};
use ornis_services::{Ground, OpenFolder, SystemError};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The identifiers of the user and the group of an account of a service, by its name.
#[cfg(target_os = "linux")]
pub type Accounts = fn(&str) -> Option<(u32, u32)>;

/// The folders of this computer, through the door that makes them.
pub struct SystemPlaces {
    ground: Arc<dyn Ground>,
    #[cfg(target_os = "linux")]
    accounts: Accounts,
}

/// What a failure of the disk under `folder` is: no name of a file is to blame.
fn of_disk(error: &std::io::Error) -> BackupError {
    BackupError::System(error.kind())
}

impl SystemPlaces {
    /// The folders that `ground` makes.
    #[cfg(target_os = "linux")]
    pub fn new(ground: Arc<dyn Ground>, accounts: Accounts) -> Self {
        Self { ground, accounts }
    }

    /// The folders that `ground` makes.
    #[cfg(windows)]
    pub fn new(ground: Arc<dyn Ground>) -> Self {
        Self { ground }
    }

    /// The accounts whose files `folder` may have.
    #[cfg(target_os = "linux")]
    fn owners(&self, folder: &Folder) -> Result<Arc<[u32]>, BackupError> {
        const SYSTEM: u32 = 0;
        let ornis = ornis_module::Owner::Ornis.service();
        let mut owners = match folder.purpose {
            // The system writes the secrets of a service, and `ornis` its configuration.
            Purpose::Secrets | Purpose::Private | Purpose::Configuration => vec![SYSTEM],
            _ => Vec::new(),
        };
        let own = (!matches!(folder.purpose, Purpose::Private)).then(|| folder.owner.service());
        let writes_too = (folder.purpose == Purpose::Configuration).then_some(ornis);
        for name in own.into_iter().chain(writes_too) {
            let account = (self.accounts)(name.as_str());
            owners.push(account.ok_or(BackupError::System(ErrorKind::NotFound))?.0);
        }
        Ok(owners.into())
    }

    #[cfg(target_os = "linux")]
    fn open(&self, folder: &Folder) -> Result<OpenFolder, BackupError> {
        OpenFolder::open(&folder.path, self.owners(folder)?).map_err(|error| of_disk(&error))
    }

    #[cfg(windows)]
    #[allow(
        clippy::unused_self,
        reason = "the other half is the function of Linux, which asks for the accounts"
    )]
    fn open(&self, folder: &Folder) -> Result<OpenFolder, BackupError> {
        OpenFolder::open(&folder.path).map_err(|error| of_disk(&error))
    }

    /// Delete the folder `exchange` with everything in it, and make it again, for `purpose`. The removal closes it to its
    /// module before it looks at what is in it, so the work has an end.
    fn renew(&self, exchange: &Folder, purpose: Purpose) -> Result<(), BackupError> {
        let new = Folder {
            purpose,
            ..exchange.clone()
        };
        let made = self.ground.remove(std::slice::from_ref(exchange));
        let made = made.and_then(|()| self.ground.make(&[new]));
        made.map_err(|_| BackupError::System(ErrorKind::Other))
    }
}

impl Places for SystemPlaces {
    fn read(&self, folder: &Folder, left_out: LeftOut<'_>, visit: Visit<'_>) -> Result<(), BackupError> {
        let level = self.open(folder)?;
        let mut walk = Walk {
            owner: folder.owner.as_str(),
            names: Names::default(),
            left_out,
            visit,
            room: ManifestRoom::default(),
        };
        walk.through(level)
    }

    fn bytes(&self, folder: &Folder) -> Result<u64, BackupError> {
        self.ground.bytes_in(&folder.path).map_err(|error| match error {
            SystemError::Failed(ErrorKind::FileTooLarge, _) => BackupError::Files(folder.owner.as_str().to_owned()),
            SystemError::Failed(kind, _) => BackupError::System(kind),
            _ => BackupError::System(ErrorKind::Other),
        })
    }

    fn room(&self, folder: &Folder) -> Result<u64, BackupError> {
        let room = SystemRoom::new(&folder.path).room();
        room.map(|room| room.free)
            .map_err(|_| BackupError::System(ErrorKind::Other))
    }

    fn is_there(&self, folder: &Folder) -> Result<bool, BackupError> {
        let is_there = self.ground.has_folder(&folder.path);
        is_there.map_err(|_| BackupError::System(ErrorKind::Other))
    }

    fn empty(&self, exchange: &Folder) -> Result<(), BackupError> {
        self.renew(exchange, exchange.purpose.clone())
    }

    fn close(&self, exchange: &Folder) -> Result<Box<dyn Filling>, BackupError> {
        self.renew(exchange, Purpose::Private)?;
        Ok(Box::new(Closed(exchange.path.clone())))
    }

    fn give(&self, exchange: &Folder) -> Result<(), BackupError> {
        #[cfg(target_os = "linux")]
        {
            // The files first, and then the folder.
            let account = (self.accounts)(exchange.owner.service().as_str());
            let (user, group) = account.ok_or(BackupError::System(ErrorKind::NotFound))?;
            ornis_services::give_folder(&exchange.path, user, group).map_err(|error| of_disk(&error))?;
        }
        // On Windows what is inside takes the entries of the folder.
        let made = self.ground.make(std::slice::from_ref(exchange));
        made.map_err(|_| BackupError::System(ErrorKind::Other))
    }
}

/// A folder that only the system opens, so nobody changes what a path in it leads to.
struct Closed(PathBuf);

impl Closed {
    /// The place of `path`, whose folders are made. It is checked again: a path never leaves the folder.
    fn place(&self, path: &str) -> Result<PathBuf, BackupError> {
        Names::default().add(path)?;
        let place = path.split('/').fold(self.0.clone(), |place, name| place.join(name));
        let above = place.parent().unwrap_or(Path::new(&self.0));
        std::fs::create_dir_all(above).map_err(|error| of_disk(&error))?;
        Ok(place)
    }
}

impl Filling for Closed {
    fn empty_folder(&mut self, path: &str) -> Result<(), BackupError> {
        std::fs::create_dir_all(self.place(path)?).map_err(|error| of_disk(&error))
    }

    fn file(&mut self, path: &str, content: &mut dyn Read) -> Result<(), BackupError> {
        let mut file = File::create_new(self.place(path)?).map_err(|error| of_disk(&error))?;
        copy_wiped(content, &mut file).map_err(|error| of_disk(&error))
    }
}

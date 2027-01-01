//! The interface of the folders and the secret files of an installation.

use crate::error::SystemError;
use ornis_module::{Folder, Service, ServiceName};
use std::path::Path;

/// The folder to make inside one that a person chose (PRC-5.2, operation 8).
pub struct Inside<'given> {
    /// Its name.
    pub name: &'given str,
    /// The services of the installation: none of their accounts may own or replace the chosen folder.
    pub services: &'given [Service],
    /// Whether a folder, by the path that the system gives for it once it is open, may be chosen.
    pub may_be_chosen: &'given dyn Fn(&Path) -> bool,
}

/// The file that says which folder of backups it is (BKP-1.10).
const WHICH: &str = "ornis-folder.json";

impl Inside<'_> {
    /// What a folder holds from its first use on. That of the seals has no file of its own, and is known by being there.
    pub(crate) fn first_file(&self) -> Option<&'static str> {
        (self.name == "ornis-backups").then_some(WHICH)
    }
}

/// The folders of an installation and what is in the secret ones.
pub trait Ground: Send + Sync {
    /// Say which folder was already there and is not of the system, is a link, or holds anything but
    /// others of `folders` (PRC-5.9). It changes nothing.
    fn check(&self, folders: &[Folder]) -> Result<(), SystemError>;

    /// Make `folders`, in their order, each with its owner and its permissions. One that is there
    /// takes them; one that is a link, or whose parent another account writes, is refused.
    fn make(&self, folders: &[Folder]) -> Result<(), SystemError>;

    /// Delete `folders` with everything in them, in the opposite order. No link in them is followed,
    /// and one that does not exist is already deleted.
    fn remove(&self, folders: &[Folder]) -> Result<(), SystemError>;

    /// Give the folder `from` the name `to` beside it, which nothing has, whole and on the disk when it
    /// returns.
    fn rename(&self, from: &Path, to: &Path) -> Result<(), SystemError>;

    /// Whether the folder `path` exists.
    fn has_folder(&self, path: &Path) -> Result<bool, SystemError>;

    /// The bytes of the files under the folder `path`; no link in it is followed.
    fn bytes_in(&self, path: &Path) -> Result<u64, SystemError>;

    /// Delete the secret file `name` of the secret folder `folder`. One that does not exist is deleted.
    fn remove_secret(&self, folder: &Folder, name: &str) -> Result<(), SystemError>;

    /// Write secret files, each a name and its content, in the secret folder `folder`: all of them whole
    /// beside the old ones, with their owner and their permissions, and only then in their places
    /// (PRC-5.7). In a folder that its owner writes too, the owner may write them.
    fn write_secrets(&self, folder: &Folder, files: &[(&str, &[u8])]) -> Result<(), SystemError>;

    /// Let the service `reader` read the secret file `name` of `folder` too, and nothing else of it: the certificate of Ceyx,
    /// for the page of a pause (NET-4.7). Again, it changes nothing. On Linux both have one account, and the unit of the
    /// reader opens only that file.
    fn open_secret(&self, _folder: &Folder, _name: &str, _reader: &ServiceName) -> Result<(), SystemError> {
        Ok(())
    }

    /// Whether the secret file `path` exists.
    fn has_secret(&self, path: &Path) -> Result<bool, SystemError>;

    /// The content of the secret file `path`, or `None` when it does not exist: only for a certificate, which
    /// is no secret itself.
    fn read_secret(&self, path: &Path) -> Result<Option<Vec<u8>>, SystemError>;

    /// Make the folder `inside` in `chosen`, a folder of a person, for the account of `ornis` alone. A
    /// `chosen` that is a link or is reached through one, that may not be chosen, or that an account of
    /// the installation owns or can replace is [`SystemError::Taken`]; one of a disk that does not serve is
    /// [`SystemError::Unfit`], and nothing is made there.
    fn make_inside(&self, chosen: &Path, inside: &Inside<'_>) -> Result<(), SystemError> {
        self.make_inside_a_disk(chosen, inside, false).map(drop)
    }

    /// The same. With `may_lack_owners`, a disk of Windows that keeps no owner of its files serves too, which is only for
    /// what is encrypted and signed. Whether the disk keeps them: without that, the new folder has no rights of its own.
    fn make_inside_a_disk(
        &self,
        chosen: &Path,
        inside: &Inside<'_>,
        may_lack_owners: bool,
    ) -> Result<bool, SystemError>;

    /// The same for a folder that `ornis` used before, which it may have lost: one that is not there any more, or that does not hold
    /// what `ornis` put in it at its first use, is [`SystemError::Taken`], because another disk, or none, has its place (BKP-1.10).
    fn give_again(&self, chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
        if !self.was_used(chosen, inside)? {
            return Err(SystemError::Taken(chosen.to_owned()));
        }
        // What has no owners was accepted only for the backups.
        self.make_inside_a_disk(chosen, inside, inside.first_file().is_some())
    }

    /// Whether `ornis` used the folder `inside` of `chosen`, which is opened without following a link. It changes nothing. A ground that
    /// does not say it gives nothing again.
    fn was_used(&self, _chosen: &Path, _inside: &Inside<'_>) -> Result<bool, SystemError> {
        Ok(false)
    }

    /// Let the account of `ornis` read the folder `inside` of `chosen`, and the files of it with a name of a backup, each opened without
    /// following a link. Nothing is made, and nobody has less than before. Whether there is such a folder. What may not be chosen is
    /// refused as in [`make_inside_a_disk`](Self::make_inside_a_disk), but any disk serves. A ground that does not do it refuses.
    fn let_read_backups(&self, _chosen: &Path, _inside: &Inside<'_>) -> Result<bool, SystemError> {
        Err(SystemError::from(std::io::Error::from(std::io::ErrorKind::Unsupported)))
    }
}

//! The interface of the folders and the secret files of an installation.

use crate::error::SystemError;
use ornis_module::{Folder, Service};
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
    /// (PRC-5.7).
    fn write_secrets(&self, folder: &Folder, files: &[(&str, &[u8])]) -> Result<(), SystemError>;

    /// Whether the secret file `path` exists.
    fn has_secret(&self, path: &Path) -> Result<bool, SystemError>;

    /// The content of the secret file `path`, or `None` when it does not exist: only for a certificate, which
    /// is no secret itself.
    fn read_secret(&self, path: &Path) -> Result<Option<Vec<u8>>, SystemError>;

    /// Make the folder `inside` in `chosen`, a folder of a person, for the account of `ornis` alone. A
    /// `chosen` that is a link or is reached through one, that may not be chosen, or that an account of
    /// the installation owns or can replace is [`SystemError::Taken`].
    fn make_inside(&self, chosen: &Path, inside: &Inside<'_>) -> Result<(), SystemError>;
}

//! The interface of the folders and the secret files of an installation.

use crate::error::SystemError;
use ornis_module::Folder;
use std::path::Path;

/// The folders of an installation and what is in the secret ones.
pub trait Ground: Send + Sync {
    /// Say which folder was already there and is not of the system, or is a link (PRC-5.9). It
    /// changes nothing.
    fn check(&self, folders: &[Folder]) -> Result<(), SystemError>;

    /// Make `folders`, in their order, each with its owner and its permissions. One that is there
    /// takes them; one that is a link, or whose parent another account writes, is refused.
    fn make(&self, folders: &[Folder]) -> Result<(), SystemError>;

    /// Delete `folders` with everything in them, in the opposite order. No link in them is followed,
    /// and one that does not exist is already deleted.
    fn remove(&self, folders: &[Folder]) -> Result<(), SystemError>;

    /// Write the secret file `name` in the secret folder `folder`: whole beside the old one, with its
    /// owner and its permissions, and then in its place (PRC-5.7).
    fn write_secret(&self, folder: &Folder, name: &str, bytes: &[u8]) -> Result<(), SystemError>;

    /// Whether the secret file `path` exists.
    fn has_secret(&self, path: &Path) -> Result<bool, SystemError>;

    /// Make the folder `name` inside `chosen`, a folder of a person, for the account of `ornis`
    /// alone (PRC-5.2, operation 8). `chosen` that is a link, or is reached through one, is
    /// [`SystemError::Taken`].
    fn make_inside(&self, chosen: &Path, name: &str) -> Result<(), SystemError>;
}

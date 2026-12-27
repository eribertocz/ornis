//! The door to the folders of an installation (ARC-2.2): reading one that another account fills, and filling the one where
//! a module finds a copy (PRC-5.6, PRC-5.9).

use ornis_backup::BackupError;
use ornis_module::Folder;
use std::io::Read;

/// What is found in a folder, with its path in it.
pub enum Found<'found> {
    /// A folder that holds nothing.
    EmptyFolder,
    /// A regular file, open: its size when it was opened, and its content.
    File {
        /// The size.
        bytes: u64,
        /// The content, of the file itself and never of what took its name: exactly as many bytes, or it ends before. A
        /// file that was not read whole, or that changed meanwhile, is refused after the visit.
        content: &'found mut dyn Read,
    },
}

/// What is done with each thing found.
pub type Visit<'visit> = &'visit mut dyn FnMut(&str, Found<'_>) -> Result<(), BackupError>;

/// Where a copy is written, in a folder that nobody else opens meanwhile.
pub trait Filling {
    /// Make the empty folder `path`.
    fn empty_folder(&mut self, path: &str) -> Result<(), BackupError>;

    /// Write the file `path`, which is new, with the whole `content`.
    fn file(&mut self, path: &str, content: &mut dyn Read) -> Result<(), BackupError>;
}

/// Which names of the first level of a folder are left out.
pub type LeftOut<'names> = &'names dyn Fn(&str) -> bool;

/// The folders of the installation.
pub trait Places: Send + Sync {
    /// Give `visit` every file and every empty folder of `folder`, by its path in byte order, but those of its first
    /// level that are `left_out`. A link of any kind, a device, a pipe, a socket, a file that changes while it is read, on
    /// Linux one of an account that is not one of the folder, and a name that does not travel are refused, and the error names it. More things
    /// than a manifest names are refused before they are read, and the error names the owner of the folder (BKP-2.10).
    fn read(&self, folder: &Folder, left_out: LeftOut<'_>, visit: Visit<'_>) -> Result<(), BackupError>;

    /// The bytes of the files in `folder`, more or less: a service may be writing there. More things than a manifest names
    /// are refused as in a reading.
    fn bytes(&self, folder: &Folder) -> Result<u64, BackupError>;

    /// The bytes that still fit in the disk of `folder`.
    fn room(&self, folder: &Folder) -> Result<u64, BackupError>;

    /// Whether `folder` exists.
    fn is_there(&self, folder: &Folder) -> Result<bool, BackupError>;

    /// Empty the folder `exchange`, whatever a module left in it, and give it to its module.
    fn empty(&self, exchange: &Folder) -> Result<(), BackupError>;

    /// Empty the folder `exchange` and close it to its module, to be filled.
    fn close(&self, exchange: &Folder) -> Result<Box<dyn Filling>, BackupError>;

    /// Give the folder `exchange`, closed and filled, to its module.
    fn give(&self, exchange: &Folder) -> Result<(), BackupError>;
}

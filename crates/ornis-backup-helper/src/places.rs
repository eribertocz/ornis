//! The door to the folders of an installation (ARC-2.2): reading one that another account fills, and filling the one where
//! a module finds a copy (PRC-5.6, PRC-5.9).

use ornis_backup::BackupError;
use ornis_module::Folder;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use zeroize::Zeroizing;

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

/// The files of a folder without folders inside, by their names: secrets, or the state of `ornis`.
pub type SmallFiles = BTreeMap<String, Zeroizing<Vec<u8>>>;

/// The folder where `folder` is kept while a restore may still be undone: beside it, with a name that no place has.
pub fn aside(folder: &Folder) -> Folder {
    let name = folder.path.file_name().unwrap_or_default().to_string_lossy();
    let path: PathBuf = folder.path.with_file_name(format!(".before-{name}"));
    Folder { path, ..folder.clone() }
}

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

    /// Give everything of `folder` another place beside it, [`aside`], when nothing is there yet: what is there is of before,
    /// also when this is done again. Then `folder` is not there, or has what an earlier try left.
    fn set_aside(&self, folder: &Folder) -> Result<(), BackupError>;

    /// Bring back what was set aside, in the place of whatever `folder` has now. With nothing aside, nothing changes.
    fn bring_back(&self, folder: &Folder) -> Result<(), BackupError>;

    /// Delete what was set aside.
    fn forget_aside(&self, folder: &Folder) -> Result<(), BackupError>;

    /// Give the folder `from`, whole, the place of `to`, whatever `to` has.
    fn take_place(&self, from: &Folder, to: &Folder) -> Result<(), BackupError>;

    /// Leave exactly `files` in `folder`, each whole and with the rights of that folder, and nothing else but those that are
    /// `left_out`. A cut leaves some of them new; the same again ends it.
    fn replace(&self, folder: &Folder, files: &SmallFiles, left_out: LeftOut<'_>) -> Result<(), BackupError>;

    /// Empty the folder `exchange`, whatever a module left in it, and give it to its module.
    fn empty(&self, exchange: &Folder) -> Result<(), BackupError>;

    /// Empty the folder `exchange` and close it to its module, to be filled.
    fn close(&self, exchange: &Folder) -> Result<Box<dyn Filling>, BackupError>;

    /// Give the folder `exchange`, closed and filled, to its module.
    fn give(&self, exchange: &Folder) -> Result<(), BackupError>;
}

/// The files of `folder`, which has only files, but those `left_out`: at most `most` bytes in all, because they are in memory.
pub fn small_files(
    places: &dyn Places,
    folder: &Folder,
    left_out: LeftOut<'_>,
    most: u64,
) -> Result<SmallFiles, BackupError> {
    let (mut files, mut left) = (SmallFiles::new(), most);
    places.read(folder, left_out, &mut |path, found| {
        if let Found::File { bytes, content } = found {
            left = left
                .checked_sub(bytes)
                .ok_or_else(|| BackupError::Files(folder.owner.as_str().to_owned()))?;
            let mut whole = Zeroizing::new(Vec::with_capacity(usize::try_from(bytes).unwrap_or_default()));
            content.read_to_end(&mut whole)?;
            files.insert(path.to_owned(), whole);
        }
        Ok(())
    })?;
    Ok(files)
}

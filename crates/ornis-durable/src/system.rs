//! A folder of the computer.

use crate::disk::{Disk, DiskError, FileName, Lock, Sync};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

/// A folder of the computer, through the standard library.
#[derive(Clone, Debug)]
pub struct SystemDisk {
    folder: PathBuf,
}

impl SystemDisk {
    /// The folder `folder`, which already exists.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    /// The path of the folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn path(&self, name: &FileName) -> PathBuf {
        self.folder.join(name.as_str())
    }

    /// Make the names of the folder durable. Windows has no such call: its file system keeps a
    /// journal of the names.
    fn sync_names(&self) -> Result<(), DiskError> {
        if cfg!(unix) {
            File::open(&self.folder)?.sync_all()?;
        }
        Ok(())
    }
}

/// The result of an operation on a file that may not exist.
fn found<T>(result: std::io::Result<T>) -> Result<Option<T>, DiskError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

impl Disk for SystemDisk {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        let file = found(File::open(self.path(name)))?;
        Ok(file.map(|file| Box::new(file) as Box<dyn Read + Send>))
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        let mut file = File::create(self.path(name))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        self.sync_names()
    }

    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError> {
        let path = self.path(name);
        let existing = found(OpenOptions::new().append(true).open(&path))?;
        let created = existing.is_none();
        let mut file = match existing {
            Some(file) => file,
            None => OpenOptions::new().append(true).create(true).open(&path)?,
        };
        file.write_all(bytes)?;
        if sync == Sync::Durable {
            file.sync_all()?;
            if created {
                self.sync_names()?;
            }
        }
        Ok(())
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        let file = OpenOptions::new().write(true).open(self.path(name))?;
        if length < file.metadata()?.len() {
            file.set_len(length)?;
            file.sync_all()?;
        }
        Ok(())
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        std::fs::rename(self.path(from), self.path(to))?;
        self.sync_names()
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        match found(std::fs::remove_file(self.path(name)))? {
            Some(()) => self.sync_names(),
            None => Ok(()),
        }
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&self.folder)? {
            let entry = entry?;
            // The path is read again: the entry of a folder may hold an old size on Windows.
            let Some(metadata) = found(std::fs::symlink_metadata(entry.path()))? else {
                continue;
            };
            let name = entry.file_name().to_str().and_then(FileName::new);
            if let Some(name) = name.filter(|_| metadata.is_file()) {
                files.push((name, metadata.len()));
            }
        }
        files.sort();
        Ok(files)
    }

    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError> {
        // Windows locks only a file opened to read or to write, not one opened only to append.
        let mut options = OpenOptions::new();
        let options = options.read(true).write(true).create(true).truncate(false);
        let file = options.open(self.path(name))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Lock::holding(file))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }
}

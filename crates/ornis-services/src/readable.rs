//! A folder of Windows of which every service may read some files (PRC-5.9, 6): the hold and the pause of `ornis`, or
//! the permission of the updater. The rest of the folder stays closed.

use ornis_durable::{Disk, DiskError, FileName, Lock, Sync, SystemDisk};
use ornis_windows::let_services_read;
use std::io::Read;

/// The folder `disk`, of which every service of the computer may read some files.
#[derive(Clone, Debug)]
pub struct ReadableDisk {
    disk: SystemDisk,
    /// The name of each file, and that of the copy that takes its place when it is replaced.
    names: Vec<String>,
}

impl ReadableDisk {
    /// The folder `disk`, whose `files` every service may read.
    pub fn new(disk: SystemDisk, files: &[&str]) -> Self {
        let names = files
            .iter()
            .flat_map(|file| [(*file).to_owned(), format!("{file}.new")]);
        Self {
            disk,
            names: names.collect(),
        }
    }
}

impl Disk for ReadableDisk {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        self.disk.reader(name)
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        self.disk.write(name, bytes)?;
        if self.names.iter().any(|known| known == name.as_str()) {
            // Before it takes its name: the services never see one that they may not read.
            let_services_read(&self.disk.folder().join(name.as_str()))?;
        }
        Ok(())
    }

    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError> {
        self.disk.append(name, bytes, sync)
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        self.disk.truncate(name, length)
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        self.disk.rename(from, to)
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        self.disk.remove(name)
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        self.disk.files()
    }

    fn is_empty(&self) -> Result<bool, DiskError> {
        self.disk.is_empty()
    }

    fn keep_private(&self, files: &[FileName]) -> Result<(), DiskError> {
        self.disk.keep_private(files)
    }

    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError> {
        self.disk.lock(name)
    }
}

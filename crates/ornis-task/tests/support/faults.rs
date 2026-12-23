//! A disk that meets a second fault some calls after the first one.

use ornis_durable::{Disk, DiskError, Fault, FileName, Lock, SimulatedDisk, Sync};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};

/// The simulated disk, which after its call `first` meets `fault` at the call `second` from there.
pub struct TwoFaults {
    pub disk: SimulatedDisk,
    pub first: usize,
    pub second: usize,
    pub fault: Fault,
    pub met: AtomicBool,
}

impl TwoFaults {
    /// Prepare the second fault once the first one is past.
    fn past(&self) -> &SimulatedDisk {
        if self.disk.calls() > self.first && !self.met.swap(true, Ordering::Relaxed) {
            self.disk.fault_at(self.second, self.fault);
        }
        &self.disk
    }
}

impl Disk for TwoFaults {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        self.disk.reader(name)
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        self.past().write(name, bytes)
    }

    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError> {
        self.past().append(name, bytes, sync)
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        self.past().truncate(name, length)
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        self.past().rename(from, to)
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        self.past().remove(name)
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

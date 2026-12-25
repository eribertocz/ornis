//! The secret folder of `ornis` as its own account uses it: it reads there, and the updater writes (PRC-5.7).

use crate::updater_call::{Operation, Secret, ask};
use ornis_durable::{Disk, DiskError, FileName, Lock, SystemDisk};
use ornis_local_call::Caller;
use ornis_module::{Owner, own_secret};
use ornis_random::{Randomness, TaskIdentifier};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// The secret folder of `ornis`.
pub struct OwnSecrets {
    folder: SystemDisk,
    updater: Arc<dyn Caller>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    /// What was written under a name that has not taken its place yet. It is only in the memory.
    unfinished: Mutex<BTreeMap<FileName, Vec<u8>>>,
}

impl OwnSecrets {
    /// The secrets in `folder`, which `updater` writes.
    pub fn new(folder: &Path, updater: Arc<dyn Caller>, randomness: Arc<dyn Randomness + Send + Sync>) -> Self {
        Self {
            folder: SystemDisk::new(folder),
            updater,
            randomness,
            unfinished: Mutex::default(),
        }
    }

    /// Have the updater write the secret `name`, or delete it.
    fn give(&self, name: &FileName, value: Option<String>) -> Result<(), DiskError> {
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| DiskError::Refused)?;
        let operation = Operation::WriteSecret {
            module: Owner::Ornis.as_str().to_owned(),
            secret: Secret::Given {
                key: name.as_str().to_owned(),
                value,
            },
        };
        ask(self.updater.as_ref(), task, &operation).map_err(|_| DiskError::Refused)
    }
}

impl Disk for OwnSecrets {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        self.folder.reader(name)
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        let mut unfinished = self.unfinished.lock().unwrap_or_else(PoisonError::into_inner);
        unfinished.insert(name.clone(), bytes.to_vec());
        Ok(())
    }

    fn append(&self, _: &FileName, _: &[u8], _: ornis_durable::Sync) -> Result<(), DiskError> {
        Err(DiskError::Refused)
    }

    fn truncate(&self, _: &FileName, _: u64) -> Result<(), DiskError> {
        Err(DiskError::Refused)
    }

    /// The updater writes the whole file beside the old one and then puts it in its place.
    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        let mut unfinished = self.unfinished.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes = unfinished.remove(from).ok_or(DiskError::Refused)?;
        let text = String::from_utf8(bytes).map_err(|_| DiskError::Refused)?;
        self.give(to, Some(text))
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        let mut unfinished = self.unfinished.lock().unwrap_or_else(PoisonError::into_inner);
        if unfinished.remove(name).is_some() {
            return Ok(());
        }
        // No other name was ever written there.
        if own_secret::ALL.contains(&name.as_str()) {
            self.give(name, None)
        } else {
            Ok(())
        }
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        self.folder.files()
    }

    fn is_empty(&self) -> Result<bool, DiskError> {
        self.folder.is_empty()
    }

    fn keep_private(&self, _: &[FileName]) -> Result<(), DiskError> {
        Err(DiskError::Refused)
    }

    fn lock(&self, _: &FileName) -> Result<Option<Lock>, DiskError> {
        Err(DiskError::Refused)
    }
}

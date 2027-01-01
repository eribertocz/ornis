//! What a person changes of the configuration in the console: first the entries of the record, and then the file, whole.

use ornis_clock::Clock;
use ornis_configuration::{CONFIGURATION_FILE, Configuration, ConfigurationError};
use ornis_durable::{Disk, DiskError, FileName, replace};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, Record, Target, TargetMember};
use std::sync::{Arc, Mutex, PoisonError};

/// Where the settings of the installation are.
#[derive(Clone)]
pub struct Settings {
    /// The folder of the configuration.
    pub configuration: Arc<dyn Disk>,
    /// The record.
    pub record: Arc<Mutex<Record>>,
    /// Where the identifiers come from.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
}

/// The target of an entry `setting.changed`: the key, never its value.
pub(crate) fn target_of(key: &str) -> Target {
    Target::new().with(TargetMember::Item, key)
}

impl Settings {
    /// The configuration as the file has it now.
    pub fn now(&self) -> Result<Configuration, ConfigurationError> {
        Configuration::of_folder(self.configuration.as_ref())
    }

    /// Write in the file what `edit` makes of it, once the record has an entry of `actor` for each of `entries`. What `edit`
    /// refuses changes nothing.
    pub fn write(
        &self,
        actor: &Actor,
        entries: Vec<(Action, Target)>,
        edit: impl FnOnce(&[u8]) -> Result<Vec<u8>, ConfigurationError>,
    ) -> Result<(), DiskError> {
        let file = FileName::new(CONFIGURATION_FILE).ok_or(DiskError::Refused)?;
        let before = self.configuration.read(&file)?.ok_or(DiskError::Missing)?;
        let after = edit(&before).map_err(|_| DiskError::Refused)?;
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| DiskError::Refused)?;
        let mut record = self.record.lock().unwrap_or_else(PoisonError::into_inner);
        for (action, target) in entries {
            let entry = NewEntry {
                actor: actor.clone(),
                action,
                target,
                task,
            };
            record.append(self.clock.as_ref(), entry).map_err(|error| error.0)?;
        }
        drop(record);
        if after == before {
            return Ok(());
        }
        replace(self.configuration.as_ref(), &file, &after)
    }
}

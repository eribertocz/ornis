//! The people of the installation on the disk (ACS-1.10): `people.json`.

use ornis_access::{PEOPLE_FILE, People, Person, Subject};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, read_document, replace_document};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The people, as the disk has them. Its copies are the same.
#[derive(Clone)]
pub struct PeopleFile {
    disk: Arc<dyn Disk>,
    people: Arc<Mutex<People>>,
}

fn file() -> Result<FileName, DiskError> {
    FileName::new(PEOPLE_FILE).ok_or(DiskError::Refused)
}

impl PeopleFile {
    /// The people of the folder `disk`; nobody of the provider `issuer` when it has no such file.
    pub fn open(disk: Arc<dyn Disk>, issuer: &str) -> Result<Self, DocumentError> {
        let people = read_document(disk.as_ref(), &file()?)?.unwrap_or_else(|| People::at(issuer));
        Ok(Self {
            disk,
            people: Arc::new(Mutex::new(people)),
        })
    }

    fn lock(&self) -> MutexGuard<'_, People> {
        self.people.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Everybody now.
    pub fn now(&self) -> People {
        self.lock().clone()
    }

    /// The person `subject` now.
    pub fn person(&self, subject: &Subject) -> Option<Person> {
        self.lock().person(subject).cloned()
    }

    /// Do `change`, on the disk when it returns. When the write fails, what the disk has is what counts
    /// (PRC-7.7).
    pub fn change<T>(&self, change: impl FnOnce(&mut People) -> T) -> Result<T, DiskError> {
        let mut people = self.lock();
        let mut changed = people.clone();
        let result = change(&mut changed);
        if changed == *people {
            return Ok(result);
        }
        let Err(error) = replace_document(self.disk.as_ref(), &file()?, &changed) else {
            *people = changed;
            return Ok(result);
        };
        if let Ok(Some(found)) = read_document::<People>(self.disk.as_ref(), &file()?)
            && found == changed
        {
            // The new content may still be lost by a power cut: it is written again before the next change.
            *people = changed;
        }
        Err(match error {
            DocumentError::Disk(error) => error,
            DocumentError::Format => DiskError::Refused,
        })
    }
}

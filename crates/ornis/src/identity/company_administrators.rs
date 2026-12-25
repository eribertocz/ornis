//! Whether somebody of the administrator group of the company still signs in (ACS-5.3). `ornis` knows no member of that
//! group: it only remembers the last time that one signed in here.

use crate::network::Change;
use ornis_access::LastAdministrator;
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use ornis_notices::Cause;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// The file of the last sign-in, in the state folder.
pub const LAST_ADMINISTRATOR_FILE: &str = "last-administrator.json";

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: Version<1>,
    #[serde(with = "ornis_clock::instant")]
    signed_in: SystemTime,
    is_empty: bool,
}

/// The administrators of an installation whose persons are those of a company.
#[derive(Clone)]
pub struct CompanyAdministrators {
    disk: Arc<dyn Disk>,
    last: Arc<Mutex<Option<LastAdministrator>>>,
}

fn file() -> Result<FileName, DiskError> {
    FileName::new(LAST_ADMINISTRATOR_FILE).ok_or(DiskError::Refused)
}

impl CompanyAdministrators {
    /// Those of the state folder `disk`.
    pub fn open(disk: Arc<dyn Disk>) -> Result<Self, DocumentError> {
        let found = read_document::<Document>(disk.as_ref(), &file()?)?;
        let last = found.map(|document| LastAdministrator {
            signed_in: document.signed_in,
            is_empty: document.is_empty,
        });
        Ok(Self {
            disk,
            last: Arc::new(Mutex::new(last)),
        })
    }

    fn last(&self) -> MutexGuard<'_, Option<LastAdministrator>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, last: LastAdministrator) -> Result<(), DocumentError> {
        let document = Document {
            version: Version,
            signed_in: last.signed_in,
            is_empty: last.is_empty,
        };
        replace_document(self.disk.as_ref(), &file()?, &document)?;
        *self.last() = Some(last);
        Ok(())
    }

    /// A member of the administrator group signed in at `now`.
    pub fn signed_in(&self, now: SystemTime) -> Result<(), DocumentError> {
        self.keep(LastAdministrator {
            signed_in: now,
            is_empty: false,
        })
    }

    /// The provider said at `now` that the group is empty.
    pub fn group_is_empty(&self, now: SystemTime) -> Result<(), DocumentError> {
        let signed_in = self.last().map_or(now, |last| last.signed_in);
        self.keep(LastAdministrator {
            signed_in,
            is_empty: true,
        })
    }

    /// The severe notice at `now`, or that it is solved. Until somebody signs in once nothing is known.
    pub fn look(&self, now: SystemTime) -> Option<Change> {
        let is_missing = (*self.last())?.is_missing(now);
        Some(if is_missing {
            Change::Found(Cause::NoAdministrator)
        } else {
            Change::Solved(Cause::NoAdministrator)
        })
    }
}

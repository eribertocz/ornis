//! "Not wanted" for the outside copy, and its undo (ADM-1.12): an entry of the record, and one key of the configuration.

use crate::not_wanted::{Item, Wish};
use ornis_clock::Clock;
use ornis_configuration::{CONFIGURATION_FILE, OutsideCopy, with_outside_copy};
use ornis_durable::{Disk, DiskError, FileName, replace};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, Record};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Whether nobody wants an outside copy now. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct Unwanted(Arc<AtomicBool>);

impl Unwanted {
    pub(super) fn of(chosen: Option<OutsideCopy>) -> Self {
        Self(Arc::new(AtomicBool::new(chosen == Some(OutsideCopy::NotWanted))))
    }

    /// Whether it is so.
    pub fn is_so(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Where such a wish is kept.
#[derive(Clone)]
pub struct SealWishes {
    /// The folder of the configuration.
    pub configuration: Arc<dyn Disk>,
    /// The record.
    pub record: Arc<Mutex<Record>>,
    /// Where the identifiers come from.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// What the running copy looks at.
    pub unwanted: Unwanted,
}

impl SealWishes {
    /// Keep `wish` of `actor`: in the record, and then in the configuration, whose undo takes the key away.
    pub fn keep(&self, actor: Actor, wish: Wish) -> Result<(), DiskError> {
        let file = FileName::new(CONFIGURATION_FILE).ok_or(DiskError::Refused)?;
        let before = self.configuration.read(&file)?.ok_or(DiskError::Missing)?;
        let chosen = (wish == Wish::NotWanted).then_some(OutsideCopy::NotWanted);
        let after = with_outside_copy(&before, chosen).map_err(|_| DiskError::Refused)?;
        let entry = NewEntry {
            actor,
            action: Action::ChoiceNotWanted,
            target: wish.target(Item::OutsideCopy),
            task: TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| DiskError::Refused)?,
        };
        let mut record = self.record.lock().unwrap_or_else(PoisonError::into_inner);
        record.append(self.clock.as_ref(), entry).map_err(|error| error.0)?;
        drop(record);
        if after != before {
            replace(self.configuration.as_ref(), &file, &after)?;
        }
        self.unwanted.0.store(chosen.is_some(), Ordering::SeqCst);
        Ok(())
    }
}

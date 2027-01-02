//! "Not wanted" for the outside copy, and its undo (ADM-1.12): an entry of the record, and one key of the configuration.

use crate::not_wanted::{Item, Wish};
use crate::settings::Settings;
use ornis_configuration::{OutsideCopy, with_outside_copy};
use ornis_durable::DiskError;
use ornis_record::{Action, Actor};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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

    pub(crate) fn set(&self, is_so: bool) {
        self.0.store(is_so, Ordering::SeqCst);
    }
}

/// Where such a wish is kept.
#[derive(Clone)]
pub struct SealWishes {
    /// The settings of the installation.
    pub settings: Settings,
    /// What the running copy looks at.
    pub unwanted: Unwanted,
}

impl SealWishes {
    /// Keep `wish` of `actor`: in the record, and then in the configuration, whose undo takes the key away.
    pub fn keep(&self, actor: &Actor, wish: Wish) -> Result<(), DiskError> {
        let chosen = (wish == Wish::NotWanted).then_some(OutsideCopy::NotWanted);
        let entry = (Action::ChoiceNotWanted, wish.target(Item::OutsideCopy));
        self.settings
            .write(actor, vec![entry], |before| with_outside_copy(before, chosen))?;
        self.unwanted.set(chosen.is_some());
        Ok(())
    }
}

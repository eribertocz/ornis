//! What a person chooses for the outside copy (BKP-4.2, BKP-4.4): it is tried before anything is turned on.

use super::copying::{Copies, Kind, NotCopied, SealDoors};
use crate::backup::{NotAllowed, allow_folder};
use crate::identity::Authorized;
use crate::not_wanted::{Item, Wish};
use crate::updater_call::Usage;
use ornis_access::ConfirmedAction;
use ornis_catalog::{ErrorKey, ErrorMessage, Key};
use ornis_clock::Clock;
use ornis_durable::DiskError;
use ornis_findings::Code;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Actor, NewEntry, Target, TargetMember};
use std::path::Path;
use std::sync::PoisonError;

/// The key of the configuration, which the entries of the record name.
pub const SEALS_SETTING: &str = "seals.outside_copy";

/// What a person chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// An outside copy.
    Copy(Kind),
    /// None: "Not wanted".
    NotWanted,
}

/// An outside copy that works.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnedOn {
    /// The addresses of the services that gave no right answer, while the other one did.
    pub silent: Vec<String>,
    /// What the person has to read of the disk of the folder.
    pub to_read: Option<Key>,
    /// Whether `ornis` sees the folder, and makes the first copy, only once it starts again.
    pub waits_for_a_start: bool,
}

/// Why nothing was turned on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotTurnedOn {
    /// The action was not confirmed (ACS-3.5).
    Unconfirmed,
    /// No service gave a right answer (`ORN_BKP_SEALS_UNREACHABLE`): what a person reads.
    Unreachable(ErrorMessage),
    /// The folder cannot be used.
    Folder(NotAllowed),
    /// The disk did not take the copy, or the record its entry.
    Disk(DiskError),
}

impl From<DiskError> for NotTurnedOn {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

impl From<NotCopied> for NotTurnedOn {
    fn from(error: NotCopied) -> Self {
        let code = Some(Code::BackupSealsUnreachable.as_str());
        match error {
            NotCopied::Unreachable => Self::Unreachable(ErrorMessage::new(ErrorKey::SEALS_UNREACHABLE, code)),
            NotCopied::Disk(error) => Self::Disk(error),
        }
    }
}

impl SealDoors {
    /// Do what a person `authorized` by a confirmation has `chosen`: a copy is made now, and only when it is right is the choice
    /// recorded. Whoever asks writes the configuration then.
    pub fn choose(&self, authorized: Authorized, chosen: Chosen, clock: &dyn Clock) -> Result<TurnedOn, NotTurnedOn> {
        let actor = authorized.actor_of(ConfirmedAction::ChangeOutsideCopy);
        let actor = actor.map_err(|_| NotTurnedOn::Unconfirmed)?;
        let Chosen::Copy(kind) = chosen else {
            self.record(
                actor,
                (Action::ChoiceNotWanted, Wish::NotWanted.target(Item::OutsideCopy)),
                clock,
            )?;
            return Ok(TurnedOn::default());
        };
        let turned_on = self.try_copy(kind)?;
        let setting = Target::new().with(TargetMember::Item, SEALS_SETTING);
        self.record(actor, (Action::SettingChanged, setting), clock)?;
        Ok(turned_on)
    }

    fn try_copy(&self, kind: Kind) -> Result<TurnedOn, NotTurnedOn> {
        let to_read = match &kind {
            Kind::Stamps(_) => None,
            Kind::Folder(folder) => self.allow(folder, Usage::Seals)?,
        };
        let copies = Copies {
            doors: self.clone(),
            kind,
        };
        let (silent, waits_for_a_start) = match copies.copy() {
            // The updater gave the folder, and the service of Linux sees it, or writes in it, once it starts again.
            Err(error) if copies.waits_for_a_start(error) => (Vec::new(), true),
            copied => (copied?, false),
        };
        Ok(TurnedOn {
            silent,
            to_read,
            waits_for_a_start,
        })
    }

    fn allow(&self, folder: &Path, usage: Usage) -> Result<Option<Key>, NotTurnedOn> {
        let asked = (folder, usage);
        allow_folder(self.updater.as_ref(), self.randomness.as_ref(), asked).map_err(NotTurnedOn::Folder)
    }

    /// Give the permission to the folder of `in_use` again, after another one that is not used had it: only one has it at a time, and
    /// nothing is made where it is not there any more. Whether it has it now.
    pub(crate) fn allow_again(&self, in_use: Option<&Kind>) -> bool {
        // What fails here is told when its next copy cannot be written.
        matches!(in_use, Some(Kind::Folder(folder)) if self.allow(folder, Usage::SealsAgain).is_ok())
    }

    fn record(&self, actor: Actor, (action, target): (Action, Target), clock: &dyn Clock) -> Result<(), NotTurnedOn> {
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| DiskError::Refused)?;
        let entry = NewEntry {
            actor,
            action,
            target,
            task,
        };
        let mut record = self.record.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(record.append(clock, entry).map_err(|error| error.0)?)
    }
}

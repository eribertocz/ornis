//! "Not wanted" and its undo (ADM-1.12): one entry of the record for each, of which the last one counts.

use ornis_record::{Action, Actor, Entry, Outcome, Record, RecordError, Target, TargetMember};
use std::collections::BTreeSet;

/// How many entries are read at a time.
const PAGE: usize = 4096;

/// What a person may not want.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item {
    /// Its own second passkey: for that person alone.
    SecondPasskey,
    /// A second administrator, for the installation.
    SecondAdministrator,
    /// An outside copy of the seals, for the installation.
    OutsideCopy,
}

impl Item {
    /// The member `item` of its entries.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SecondPasskey => "second-passkey",
            Self::SecondAdministrator => "second-administrator",
            Self::OutsideCopy => "outside-copy",
        }
    }
}

/// What a person says of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// It does not want it.
    NotWanted,
    /// It undoes that.
    Undone,
}

impl Wish {
    /// The target of the entry `choice.not_wanted` that says it of `item`.
    pub fn target(self, item: Item) -> Target {
        let target = Target::new().with(TargetMember::Item, item.as_str());
        match self {
            Self::NotWanted => target,
            Self::Undone => target.with_outcome(Outcome::Undone),
        }
    }
}

/// Who does not want a second passkey: the record is the only memory of it, and here is what was read of it.
#[derive(Debug, Default)]
pub struct WithoutSecondPasskey {
    /// The last entry that was read.
    read: u64,
    persons: BTreeSet<(String, String)>,
}

impl WithoutSecondPasskey {
    /// Read the entries that `record` has since the last time.
    pub fn follow(&mut self, record: &Record) -> Result<(), RecordError> {
        let (last, _) = record.head();
        if last < self.read {
            *self = Self::default();
        }
        while self.read < last {
            let entries = record.read(self.read + 1, PAGE)?;
            let Some(end) = entries.last().map(|entry| entry.entry) else {
                self.read = last;
                break;
            };
            entries.iter().for_each(|entry| self.take(entry));
            self.read = end;
        }
        Ok(())
    }

    fn take(&mut self, entry: &Entry) {
        let target = &entry.target.known;
        let is_one = entry.action.known() == Some(Action::ChoiceNotWanted)
            && target.get(TargetMember::Item) == Some(Item::SecondPasskey.as_str());
        let Actor::Person { issuer, subject } = &entry.actor else {
            return;
        };
        let person = (issuer.clone(), subject.clone());
        if is_one && target.outcome() == Some(Outcome::Undone) {
            self.persons.remove(&person);
        } else if is_one {
            self.persons.insert(person);
        }
    }

    /// Whether the person `issuer`, `subject` does not want one.
    pub fn has(&self, issuer: &str, subject: &str) -> bool {
        self.persons.contains(&(issuer.to_owned(), subject.to_owned()))
    }
}

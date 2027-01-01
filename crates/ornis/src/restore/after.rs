//! What the record says that was done after the instant of the backup (BKP-5.6).

use ornis_access::{Assignment, People, Subject, Taken};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, read_document};
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Entry, EntryDigest, HEAD_FILE, Outcome, Record, TargetMember};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// The items of the entry of a rotation of every key.
const EVERY_KEY: [&str; 2] = ["keys", "keys-and-root"];

/// The entries after the last one of a backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    /// The record of now goes on from that of the backup: these came later, whatever their instants say.
    Known(Vec<Entry>),
    /// It does not, as on a new computer: nobody knows them.
    Unknown,
}

/// The head of a record, as its file has it.
#[derive(Deserialize)]
struct Head {
    entries: u64,
    head: EntryDigest,
}

impl After {
    /// Those of `record` after the record whose head is in the folder `restored`, before those of the restore `task`: what
    /// is done during it is no part of what it goes back over. One without entries has no last one that
    /// another record could go on from: that of every new computer would.
    pub(super) fn of(record: &Record, restored: &dyn Disk, task: TaskIdentifier) -> Result<Self, DiskError> {
        let name = FileName::new(HEAD_FILE).ok_or(DiskError::Refused)?;
        let head: Option<Head> = read_document(restored, &name).map_err(|error| match error {
            DocumentError::Disk(error) => error,
            DocumentError::Format => DiskError::Refused,
        })?;
        let Some(head) = head.filter(|head| head.entries > 0) else {
            return Ok(Self::Unknown);
        };
        let (last, digest) = record.head();
        let later = record.read(head.entries.saturating_add(1), usize::MAX);
        let mut later = later.map_err(|error| error.0)?;
        let goes_on = match later.first() {
            Some(first) => first.previous == head.head && first.entry == head.entries + 1,
            None => last == head.entries && digest == head.head,
        };
        let own = later.iter().position(|entry| entry.task == task);
        later.truncate(own.unwrap_or(later.len()));
        // A task that was undone left nothing of what its entries say, such as whom a restore that failed took off the list.
        let undone: BTreeSet<_> = later
            .iter()
            .filter(|entry| !is_done(entry))
            .map(|entry| entry.task)
            .collect();
        later.retain(|entry| !undone.contains(&entry.task));
        Ok(if goes_on { Self::Known(later) } else { Self::Unknown })
    }

    /// Whether every key was rotated then.
    pub(super) fn has_rotated(&self) -> bool {
        let Self::Known(entries) = self else { return false };
        entries.iter().any(|entry| {
            let target = &entry.target.known;
            let is_every = target
                .get(TargetMember::Item)
                .is_some_and(|item| EVERY_KEY.contains(&item));
            entry.action.known() == Some(Action::KeyRotated) && is_every && is_done(entry)
        })
    }
}

/// Whether what `entry` says was done, and not undone.
pub(super) fn is_done(entry: &Entry) -> bool {
    entry.target.known.outcome() != Some(Outcome::Undone)
}

/// What holds of one person at the end of the entries.
#[derive(Default)]
struct AtTheEnd {
    is_removed: bool,
    is_deactivated: bool,
    role: Option<Assignment>,
    passkeys: Vec<String>,
    /// Whether something was given to it, which a restore may take back.
    was_given: bool,
    /// Whether it was activated, and not deactivated again.
    is_active_again: bool,
}

impl AtTheEnd {
    fn follow(&mut self, entry: &Entry) {
        let target = &entry.target.known;
        match entry.action.known() {
            // An invitation that was cancelled removes who it was for.
            Some(Action::PersonRemoved | Action::LinkCancelled) => self.is_removed = true,
            Some(Action::PersonDeactivated) => (self.is_deactivated, self.is_active_again) = (true, false),
            Some(Action::PersonActivated) => (self.is_deactivated, self.is_active_again) = (false, true),
            Some(Action::PersonInvited | Action::PersonJoined) => self.was_given = true,
            Some(Action::RoleChanged) => {
                let role = target
                    .get(TargetMember::New)
                    .and_then(|role| Assignment::of_key(role).ok());
                (self.role, self.was_given) = (role.or(self.role), true);
            }
            Some(Action::PasskeyRemoved) => self.passkeys.extend(target.get(TargetMember::Item).map(str::to_owned)),
            _ => {}
        }
    }

    fn taken(&self) -> Vec<Taken> {
        if self.is_removed {
            return vec![Taken::Person];
        }
        let role = self.role.map(Taken::Role);
        let entry = self.is_deactivated.then_some(Taken::Entry);
        let passkeys = self.passkeys.iter().cloned().map(Taken::Passkey);
        role.into_iter().chain(entry).chain(passkeys).collect()
    }
}

/// What the entries after a backup say of the people of one provider (BKP-5.12): for each person counts what holds at the
/// end of them.
pub struct OfPeople(BTreeMap<Subject, AtTheEnd>);

impl OfPeople {
    /// What `entries` say of the people of the provider `issuer`.
    pub fn of(entries: &[Entry], issuer: &str) -> Self {
        let mut people = BTreeMap::<Subject, AtTheEnd>::new();
        for entry in entries.iter().filter(|entry| is_done(entry)) {
            let target = &entry.target.known;
            let subject = target.get(TargetMember::Subject).map(str::to_owned);
            let subject = subject.and_then(|subject| Subject::try_from(subject).ok());
            if let Some(subject) = subject.filter(|_| target.get(TargetMember::Issuer) == Some(issuer)) {
                people.entry(subject).or_default().follow(entry);
            }
        }
        Self(people)
    }

    /// What a person says of a list whose entries nobody has: those `taken_off` it do not sign in any more.
    pub fn off_the_list(taken_off: Vec<Subject>) -> Self {
        let off = || AtTheEnd {
            is_deactivated: true,
            ..AtTheEnd::default()
        };
        Self(taken_off.into_iter().map(|subject| (subject, off())).collect())
    }

    /// What was taken from each.
    pub fn taken(&self) -> Vec<(Subject, Taken)> {
        let people = self.0.iter();
        let taken = people.flat_map(|(subject, end)| end.taken().into_iter().map(|taken| (subject.clone(), taken)));
        taken.collect()
    }

    /// Who had something that the `restored` people do not give it: it came after the backup, or its role
    /// or its activation did.
    pub fn not_given(&self, restored: &People) -> Vec<Subject> {
        let is_less = |(subject, end): &(&Subject, &AtTheEnd)| {
            let person = restored.person(subject).filter(|person| !person.is_removed);
            let has_role = |role: Assignment| person.is_some_and(|person| role.only_adds(person.role));
            let has_less = end.was_given && (person.is_none() || end.role.is_some_and(|role| !has_role(role)));
            let is_shut = end.is_active_again && person.is_some_and(|person| person.is_deactivated);
            !end.is_removed && (has_less || is_shut)
        };
        let people = self.0.iter().filter(is_less);
        people.map(|(subject, _)| subject.clone()).collect()
    }
}

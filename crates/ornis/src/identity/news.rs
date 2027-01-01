//! What somebody did and others have to know (ACS-3.7, IDP-4.11): read from the record, which has it before anything
//! else happens, so that neither a cut nor a stop hides it.

use crate::not_wanted::Item;
use crate::seals::SEALS_SETTING;
use ornis_access::{Assignment, People, ProductRole, Subject};
use ornis_catalog::{Catalog, Key, Message};
use ornis_clock::Zone;
use ornis_configuration::{BACKUP_DAILY, BACKUP_FOLDER, BACKUP_WEEKLY};
use ornis_notices::{Board, Cause, Letter, Person, action_on, words_of};
use ornis_record::{Action, Actor, Entry, Outcome, Record, TargetMember};
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// What the entries of the recovery key name.
pub const RECOVERY_KEY: &str = "recovery-key";

/// The text of `action` in the record (`spec/reference/texts.md`), when it has one of its own.
pub const fn text_of(action: Action) -> Option<Key> {
    Some(match action {
        Action::RoleChanged => Key::RECORD_ROLE_CHANGED,
        Action::PersonInvited => Key::RECORD_PERSON_INVITED,
        Action::PersonRegistering => Key::RECORD_PERSON_REGISTERING,
        Action::PersonConfirmed => Key::RECORD_PERSON_CONFIRMED,
        Action::PersonDeactivated => Key::RECORD_PERSON_DEACTIVATED,
        Action::PersonActivated => Key::RECORD_PERSON_ACTIVATED,
        Action::PersonRemoved => Key::RECORD_PERSON_REMOVED,
        Action::LinkUsed => Key::RECORD_LINK_USED,
        Action::LinkCancelled => Key::RECORD_LINK_CANCELLED,
        Action::PasskeyAdded => Key::RECORD_PASSKEY_ADDED,
        Action::PasskeyRemoved => Key::RECORD_PASSKEY_REMOVED,
        Action::PasskeyReviewed => Key::RECORD_PASSKEY_REVIEWED,
        Action::AdministratorsReviewed => Key::RECORD_ADMINISTRATORS_REVIEWED,
        Action::SettingChanged => Key::RECORD_SETTING_CHANGED,
        Action::ArchiveRemoved => Key::RECORD_ARCHIVE_REMOVED,
        Action::UninstallRequested => Key::RECORD_UNINSTALL_REQUESTED,
        Action::Uninstall => Key::RECORD_UNINSTALL,
        Action::Upgrade => Key::RECORD_UPGRADE,
        Action::Restore => Key::RECORD_RESTORE,
        Action::Rescue => Key::RECORD_RESCUE,
        Action::ExposureChanged => Key::RECORD_EXPOSURE_CHANGED,
        Action::KeyRotated => Key::RECORD_KEY_ROTATED,
        Action::KeyReviewed => Key::RECORD_KEY_REVIEWED,
        Action::ChoiceNotWanted => Key::RECORD_NOT_WANTED,
        Action::TaskSettled => Key::RECORD_TASK_SETTLED,
        Action::RecordReviewed => Key::RECORD_REVIEWED,
        Action::CertificateLoaded => Key::RECORD_CERTIFICATE_LOADED,
        Action::DomainPermission => Key::RECORD_DOMAIN_PERMISSION,
        Action::TermsAccepted => Key::RECORD_TERMS_ACCEPTED,
        Action::PersonJoined | Action::Backup | Action::Paused | Action::Resumed => return None,
    })
}

/// One action of ACS-3.5 that an administrator did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sensitive {
    /// Who did it.
    pub actor: Person,
    /// The text of what it did.
    pub action: Key,
    /// Which setting or choice, by its identifier and never by its value.
    pub item: Option<String>,
    /// The person whom it concerns.
    pub concerned: Option<Person>,
    /// When.
    pub instant: SystemTime,
}

/// Whether `entry` is about the role of an administrator.
fn is_of_administrator(entry: &Entry) -> bool {
    let members = [TargetMember::Old, TargetMember::New, TargetMember::Role];
    let roles = members.into_iter().filter_map(|member| entry.target.known.get(member));
    let mut roles = roles.filter_map(|role| Assignment::of_key(role).ok());
    roles.any(|role| role.holds(ProductRole::Administrator))
}

/// Whether the item of `entry` is one of `items`.
fn is_any_of(entry: &Entry, items: &[&str]) -> bool {
    let item = entry.target.known.get(TargetMember::Item);
    item.is_some_and(|item| items.contains(&item))
}

impl Sensitive {
    /// What `entry` says, when it is an action that was confirmed (ACS-3.5) and done.
    pub fn of(entry: &Entry) -> Option<Self> {
        let Actor::Person { issuer, subject } = &entry.actor else {
            return None;
        };
        let action = entry.action.known()?;
        let is_confirmed = match action {
            Action::PersonRegistering
            | Action::PersonConfirmed
            | Action::Restore
            | Action::ArchiveRemoved
            | Action::ExposureChanged
            | Action::KeyRotated
            | Action::UninstallRequested => true,
            Action::SettingChanged => is_any_of(entry, &[BACKUP_FOLDER, BACKUP_DAILY, BACKUP_WEEKLY, SEALS_SETTING]),
            Action::ChoiceNotWanted => is_any_of(entry, &[Item::OutsideCopy.as_str()]),
            Action::RoleChanged
            | Action::PersonInvited
            | Action::PersonDeactivated
            | Action::PersonActivated
            | Action::PasskeyRemoved
            | Action::PersonRemoved => is_of_administrator(entry),
            _ => false,
        };
        let target = &entry.target.known;
        if !is_confirmed || target.outcome() == Some(Outcome::Undone) {
            return None;
        }
        Some(Self {
            actor: Person {
                issuer: issuer.clone(),
                subject: subject.clone(),
            },
            action: text_of(action)?,
            item: target.get(TargetMember::Item).map(ToOwned::to_owned),
            concerned: concerned(entry),
            instant: entry.instant,
        })
    }
}

/// The person whom `entry` concerns.
fn concerned(entry: &Entry) -> Option<Person> {
    let target = &entry.target.known;
    let person = target
        .get(TargetMember::Issuer)
        .zip(target.get(TargetMember::Subject))?;
    Some(Person {
        issuer: person.0.to_owned(),
        subject: person.1.to_owned(),
    })
}

/// What an entry of the record tells somebody.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// An administrator did an action that is confirmed.
    Sensitive(Sensitive),
    /// `ornis` removed a passkey of this person that was not made from Ornis.
    PasskeyRemoved(Person),
    /// An administrator reviewed that.
    PasskeyReviewed(Person),
    /// This person made a second passkey, then.
    PasskeyAdded(Person, SystemTime),
}

impl News {
    /// What `entry` tells, if anything.
    pub fn of(entry: &Entry) -> Option<Self> {
        match entry.action.known()? {
            Action::PasskeyRemoved if entry.actor == Actor::ORNIS => concerned(entry).map(Self::PasskeyRemoved),
            Action::PasskeyReviewed => concerned(entry).map(Self::PasskeyReviewed),
            Action::PasskeyAdded => concerned(entry).map(|person| Self::PasskeyAdded(person, entry.instant)),
            _ => Sensitive::of(entry).map(Self::Sensitive),
        }
    }

    /// Change `board` with it.
    fn apply(&self, board: &mut Board, people: &People, now: SystemTime) {
        let removed = |person: &Person| Cause::PasskeyRemoved {
            person: person.clone(),
            name: name_of(people, person),
        };
        match self {
            Self::Sensitive(done) if has_another(people, &done.actor) => {
                let cause = Cause::SensitiveChange {
                    person: done.actor.clone(),
                    name: name_of(people, &done.actor),
                    action: done.action,
                    item: done.item.clone(),
                };
                board.happened(cause, 1, now);
            }
            Self::PasskeyRemoved(person) => {
                // The person is told too, not only those who act on it (IDP-4.11).
                board.happened_for(person.clone(), removed(person), now);
                board.happened(removed(person), 1, now);
            }
            Self::PasskeyReviewed(person) => board.solved(&removed(person)),
            Self::Sensitive(_) | Self::PasskeyAdded(..) => {}
        }
    }
}

/// Change `board` when `entry` says that the recovery key changed, or that an administrator reviewed that (BKP-2.11).
fn tell_of_recovery_key(entry: &Entry, board: &mut Board, now: SystemTime) {
    let target = &entry.target.known;
    let is_done = target.outcome() != Some(Outcome::Undone);
    if target.get(TargetMember::Item) != Some(RECOVERY_KEY) || !is_done {
        return;
    }
    match entry.action.known() {
        Some(Action::KeyRotated) => board.happened(Cause::RecoveryKeyChanged, 1, now),
        Some(Action::KeyReviewed) => board.solved(&Cause::RecoveryKeyChanged),
        _ => {}
    }
}

/// The name of `person`, who may have been removed.
fn name_of(people: &People, person: &Person) -> String {
    let subject = Subject::try_from(person.subject.clone()).ok();
    let known = subject.and_then(|subject| people.person(&subject).map(|person| person.name.clone()));
    known.unwrap_or_else(|| person.subject.clone())
}

/// Whether `people` has an administrator besides `actor`.
fn has_another(people: &People, actor: &Person) -> bool {
    let is_other = |administrator: &Person| administrator != actor;
    administrators(people).iter().any(is_other)
}

/// The administrators who can sign in.
fn administrators(people: &People) -> Vec<Person> {
    let active = people
        .present()
        .filter(|person| person.is_active_administrator(people.issuer()));
    let active = active.map(|person| Person {
        issuer: people.issuer().to_owned(),
        subject: person.subject.to_string(),
    });
    active.collect()
}

/// Put in `board` what the record has since the last entry that was told, and give it for the mails. The first time nothing is told: what was done before is no news. When the record cannot be read it is
/// tried again.
pub fn tell(board: &mut Board, record: &Mutex<Record>, people: &People, now: SystemTime) -> Vec<News> {
    let record = record.lock().unwrap_or_else(PoisonError::into_inner);
    let (last, _) = record.head();
    // A record that a restore brought has fewer entries than were told.
    let Some(told) = board.told().filter(|told| *told <= last) else {
        board.tell_up_to(last);
        return Vec::new();
    };
    if told == last {
        return Vec::new();
    }
    let Ok(entries) = record.read(told + 1, usize::MAX) else {
        return Vec::new();
    };
    drop(record);
    entries.iter().for_each(|entry| tell_of_recovery_key(entry, board, now));
    let mut said = BTreeSet::new();
    // One order may change several settings, and each is told; two that a person knows by the same words are told once.
    let mut is_another = |entry: &&Entry| {
        let item = entry.target.known.get(TargetMember::Item).unwrap_or_default();
        let words = words_of(item).map(Key::identifier).unwrap_or(item);
        entry.action.known() != Some(Action::SettingChanged) || said.insert((entry.task, words.to_owned()))
    };
    let sensitive = entries.iter().filter(|entry| News::of(entry).is_some());
    let news: Vec<News> = sensitive.filter(&mut is_another).filter_map(News::of).collect();
    news.iter().for_each(|one| one.apply(board, people, now));
    board.tell_up_to(last);
    news
}

/// The mails of `news`. None holds a link.
pub fn letters(news: &News, people: &People, catalog: &Catalog, zone: &Zone) -> Vec<(Person, Letter)> {
    match news {
        News::Sensitive(done) => of_sensitive(done, people, catalog, zone),
        News::PasskeyAdded(person, instant) => {
            let text = Message::new(Key::MAIL_PASSKEY_ADDED).with("time", zone.written(*instant));
            vec![(person.clone(), letter(catalog, &text))]
        }
        News::PasskeyRemoved(_) | News::PasskeyReviewed(_) => Vec::new(),
    }
}

/// The letter with `text`, about a change.
fn letter(catalog: &Catalog, text: &Message) -> Letter {
    Letter {
        subject: catalog.render(&Message::new(Key::MAIL_ACTION_SUBJECT)),
        text: catalog.render(text),
    }
}

/// The mails of `sensitive`: one for each administrator, whoever did it too, and one for the person whom it concerns.
fn of_sensitive(sensitive: &Sensitive, people: &People, catalog: &Catalog, zone: &Zone) -> Vec<(Person, Letter)> {
    let mut receivers = administrators(people);
    receivers.extend(sensitive.concerned.clone());
    receivers.sort();
    receivers.dedup();
    let message = match &sensitive.concerned {
        Some(person) => Message::new(Key::MAIL_ACTION_PERSON).with("person", name_of(people, person)),
        None => Message::new(Key::MAIL_ACTION),
    };
    let action = action_on(sensitive.action, sensitive.item.as_deref());
    let message = message
        .with_text("action", action)
        .with("actor", name_of(people, &sensitive.actor))
        .with("time", zone.written(sensitive.instant));
    let letter = letter(catalog, &message);
    receivers.into_iter().map(|person| (person, letter.clone())).collect()
}

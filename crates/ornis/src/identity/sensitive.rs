//! What an administrator did and the others have to know (ACS-3.7): read from the record, which has it before anything
//! else happens, so that neither a cut nor a stop hides it.

use ornis_access::{Assignment, People, ProductRole, Subject};
use ornis_catalog::{Catalog, Key, Message};
use ornis_clock::Zone;
use ornis_notices::{Board, Cause, Letter, Person};
use ornis_record::{Action, Actor, Entry, Outcome, Record, TargetMember};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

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
        Action::PasskeyRemoved => Key::RECORD_PASSKEY_REMOVED,
        Action::PasskeyReviewed => Key::RECORD_PASSKEY_REVIEWED,
        Action::AdministratorsReviewed => Key::RECORD_ADMINISTRATORS_REVIEWED,
        Action::SettingChanged => Key::RECORD_SETTING_CHANGED,
        Action::ArchiveRemoved => Key::RECORD_ARCHIVE_REMOVED,
        Action::Uninstall => Key::RECORD_UNINSTALL,
        Action::Upgrade => Key::RECORD_UPGRADE,
        Action::Restore => Key::RECORD_RESTORE,
        Action::Rescue => Key::RECORD_RESCUE,
        Action::ExposureChanged => Key::RECORD_EXPOSURE_CHANGED,
        Action::KeyRotated => Key::RECORD_KEY_ROTATED,
        Action::ChoiceNotWanted => Key::RECORD_NOT_WANTED,
        Action::TaskSettled => Key::RECORD_TASK_SETTLED,
        Action::RecordReviewed => Key::RECORD_REVIEWED,
        Action::PersonJoined | Action::Backup => return None,
    })
}

/// One action of ACS-3.5 that an administrator did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sensitive {
    /// Who did it.
    pub actor: Person,
    /// The text of what it did.
    pub action: Key,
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
            | Action::KeyRotated
            | Action::Uninstall => true,
            Action::RoleChanged
            | Action::PersonInvited
            | Action::PersonDeactivated
            | Action::PersonActivated
            | Action::PersonRemoved => is_of_administrator(entry),
            _ => false,
        };
        let target = &entry.target.known;
        if !is_confirmed || target.outcome() == Some(Outcome::Undone) {
            return None;
        }
        let concerned = target
            .get(TargetMember::Issuer)
            .zip(target.get(TargetMember::Subject))
            .map(|(issuer, subject)| Person {
                issuer: issuer.to_owned(),
                subject: subject.to_owned(),
            });
        Some(Self {
            actor: Person {
                issuer: issuer.clone(),
                subject: subject.clone(),
            },
            action: text_of(action)?,
            concerned,
            instant: entry.instant,
        })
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

/// Put in `board` what administrators did since the last entry that was told, a notice for the others, and give it for
/// the mails. The first time nothing is told: what was done before is no news. When the record cannot be read it is
/// tried again.
pub fn tell(board: &mut Board, record: &Mutex<Record>, people: &People, now: SystemTime) -> Vec<Sensitive> {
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
    let done: Vec<Sensitive> = entries.iter().filter_map(Sensitive::of).collect();
    for sensitive in &done {
        if has_another(people, &sensitive.actor) {
            let cause = Cause::SensitiveChange {
                person: sensitive.actor.clone(),
                name: name_of(people, &sensitive.actor),
                action: sensitive.action,
            };
            board.happened(cause, 1, now);
        }
    }
    board.tell_up_to(last);
    done
}

/// The mails of `sensitive`, one for each administrator, whoever did it too, and one for the person whom it concerns. None
/// holds a link.
pub fn letters(sensitive: &Sensitive, people: &People, catalog: &Catalog, zone: &Zone) -> Vec<(Person, Letter)> {
    let mut receivers = administrators(people);
    receivers.extend(sensitive.concerned.clone());
    receivers.sort();
    receivers.dedup();
    let message = match &sensitive.concerned {
        Some(person) => Message::new(Key::MAIL_ACTION_PERSON).with("person", name_of(people, person)),
        None => Message::new(Key::MAIL_ACTION),
    };
    let message = message
        .with_text("action", Message::new(sensitive.action))
        .with("actor", name_of(people, &sensitive.actor))
        .with("time", zone.written(sensitive.instant));
    let letter = Letter {
        subject: catalog.render(&Message::new(Key::MAIL_ACTION_SUBJECT)),
        text: catalog.render(&message),
    };
    receivers.into_iter().map(|person| (person, letter.clone())).collect()
}

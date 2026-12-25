//! Every person of the bundled provider (ACS-1.10, ACS-3): the document of `people.json`, and the changes that
//! an administrator asks for. A change is decided here whole; what the provider has to be told of it stays
//! in the document until it is done.

use crate::person::{LONGEST_NAME, Pending, Person, Standing, Subject, optional_instant};
use crate::role::{Assignment, ProductRole};
use ornis_durable::Version;
use ornis_findings::Code;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{Duration, SystemTime};

/// The file of the people.
pub const PEOPLE_FILE: &str = "people.json";

/// Why a change was refused. Nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It would leave no active administrator (ACS-3.1).
    LastAdministrator,
    /// An invitation cannot carry that role, or the person has not signed in yet (ACS-2.2).
    Role,
    /// Nobody has that subject, or it was removed, or the change does not apply to it as it is.
    Person,
    /// The name is empty, too long or not a text.
    Name,
    /// The mail address is not one.
    Mail,
    /// The subject was already used (ACS-1.3).
    Subject,
}

impl Refused {
    /// The code of the registry, when it has one.
    pub const fn code(self) -> Option<Code> {
        match self {
            Self::LastAdministrator => Some(Code::LastAdministrator),
            Self::Role | Self::Person | Self::Name | Self::Mail | Self::Subject => None,
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::LastAdministrator => "no active administrator would be left",
            Self::Role => "the role cannot be given to this person",
            Self::Person => "the change does not apply to this person",
            Self::Name => "the name is not valid",
            Self::Mail => "the mail address is not valid",
            Self::Subject => "the subject was already used",
        })
    }
}

impl std::error::Error for Refused {}

/// Who is invited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invited {
    /// The subject that the provider will give to it.
    pub subject: Subject,
    /// Its name.
    pub name: String,
    /// Its user name.
    pub user_name: String,
    /// Its mail address, if it was given.
    pub mail: Option<String>,
    /// Its role.
    pub role: Assignment,
}

/// The document of `people.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct People {
    version: Version<1>,
    /// The issuer that gave the subjects.
    issuer: String,
    /// Everybody, those who were removed too.
    pub(crate) people: Vec<Person>,
    /// Who confirmed the last change of address: it keeps its role with its own link (ACS-6.5).
    pub(crate) readdressed_by: Option<Subject>,
    /// When an administrator last reviewed who is one (ACS-3.8).
    #[serde(with = "optional_instant")]
    pub(crate) reviewed: Option<SystemTime>,
    /// Whether a second administrator was marked "Not wanted" (ACS-3.3).
    pub(crate) wants_one_administrator: bool,
    /// The last instant at which the provider was seen to answer: a clock behind it is wrong (IDP-4.7).
    #[serde(with = "optional_instant")]
    pub(crate) answered: Option<SystemTime>,
}

impl People {
    /// Nobody yet, at the provider `issuer`.
    pub fn at(issuer: impl Into<String>) -> Self {
        Self {
            version: Version,
            issuer: issuer.into(),
            people: Vec::new(),
            readdressed_by: None,
            reviewed: None,
            wants_one_administrator: false,
            answered: None,
        }
    }

    /// The last instant at which the provider was seen to answer.
    pub const fn answered(&self) -> Option<SystemTime> {
        self.answered
    }

    /// The provider answered at `now`. It is remembered to within `within`, so that the file is not written each
    /// time.
    pub fn provider_answered(&mut self, now: SystemTime, within: Duration) {
        let is_near = |last: SystemTime| now.duration_since(last).is_ok_and(|passed| passed < within);
        if !self.answered.is_some_and(is_near) {
            self.answered = Some(now);
        }
    }

    /// The issuer that gave the subjects.
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Everybody that is remembered, also who was removed.
    pub fn everybody(&self) -> impl Iterator<Item = &Person> {
        self.people.iter()
    }

    /// Everybody who was not removed, in the order in which they were added.
    pub fn present(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|person| !person.is_removed)
    }

    /// Everybody of whom the provider still has to be told something.
    pub fn unsettled(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|person| person.pending.is_some())
    }

    /// The person `subject`, also when it was removed.
    pub fn person(&self, subject: &Subject) -> Option<&Person> {
        self.people.iter().find(|person| person.subject == *subject)
    }

    pub(crate) fn person_mut(&mut self, subject: &Subject) -> Result<&mut Person, Refused> {
        let found = self.people.iter_mut().find(|person| person.subject == *subject);
        found.filter(|person| !person.is_removed).ok_or(Refused::Person)
    }

    /// How many administrators are active (ACS-3.1).
    pub fn active_administrators(&self) -> usize {
        let active = |person: &&Person| person.is_active_administrator(&self.issuer);
        self.people.iter().filter(active).count()
    }

    /// Do `change` on a copy, and take it only when an active administrator is left (ACS-3.1).
    pub(crate) fn keep_one<T>(&mut self, change: impl FnOnce(&mut Self) -> Result<T, Refused>) -> Result<T, Refused> {
        let mut changed = self.clone();
        let result = change(&mut changed)?;
        if self.active_administrators() > 0 && changed.active_administrators() == 0 {
            return Err(Refused::LastAdministrator);
        }
        *self = changed;
        Ok(result)
    }

    /// Add who is invited (ACS-2.2), in no group until its passkey exists.
    pub fn invite(&mut self, invited: Invited, now: SystemTime) -> Result<(), Refused> {
        if invited.role.holds(ProductRole::Administrator) {
            return Err(Refused::Role);
        }
        self.add(invited, now)
    }

    /// Add the first administrator (INS-6.5), or the one of a rescue (ADM-5.3).
    pub fn add_administrator(&mut self, invited: Invited, now: SystemTime) -> Result<(), Refused> {
        let role = Assignment::Administrator;
        self.add(Invited { role, ..invited }, now)
    }

    fn add(&mut self, invited: Invited, now: SystemTime) -> Result<(), Refused> {
        if self.person(&invited.subject).is_some() {
            return Err(Refused::Subject);
        }
        let name = valid_name(&invited.name).ok_or(Refused::Name)?;
        if !invited.mail.as_deref().is_none_or(is_mail_address) {
            return Err(Refused::Mail);
        }
        let pending = Pending {
            makes: true,
            ..Pending::default()
        };
        self.people.push(Person {
            subject: invited.subject,
            name,
            user_name: invited.user_name,
            mail: invited.mail,
            role: invited.role,
            standing: Standing::Invited,
            waits: false,
            is_deactivated: false,
            is_removed: false,
            passkeys: Vec::new(),
            admission: None,
            pending: Some(pending),
            differs: false,
            added: now,
            signed_in: None,
        });
        Ok(())
    }

    /// Give `role` to the person `subject`: the old one. One that takes a right away closes what is open
    /// before it gives the new one (ACS-1.9, ACS-4.1).
    pub fn change_role(&mut self, subject: &Subject, role: Assignment) -> Result<Assignment, Refused> {
        self.keep_one(|people| {
            let person = people.person_mut(subject)?;
            let names = role.holds(ProductRole::Administrator) && !person.role.holds(ProductRole::Administrator);
            if names && (person.standing != Standing::Active || person.signed_in.is_none()) {
                return Err(Refused::Role);
            }
            let old = std::mem::replace(&mut person.role, role);
            if !role.holds(ProductRole::Administrator) {
                person.waits = false;
            }
            person.owes().closes |= !old.only_adds(role);
            Ok(old)
        })
    }

    /// Another administrator confirms that `subject` is one again (ACS-6.5).
    pub fn confirm_administrator(&mut self, subject: &Subject, by: &Subject) -> Result<(), Refused> {
        let person = self.person_mut(subject)?;
        if !person.waits || subject == by {
            return Err(Refused::Person);
        }
        person.waits = false;
        person.owes();
        Ok(())
    }

    /// Close the door to `subject` without removing it.
    pub fn deactivate(&mut self, subject: &Subject) -> Result<(), Refused> {
        self.keep_one(|people| {
            let person = people.person_mut(subject)?;
            if std::mem::replace(&mut person.is_deactivated, true) {
                return Err(Refused::Person);
            }
            person.admission = None;
            person.owes().closes = true;
            // Its registration ended with it: with another passkey it is as it was before.
            if person.standing == Standing::Registering && !person.passkeys.is_empty() {
                person.standing = Standing::Active;
            }
            Ok(())
        })
    }

    /// Open it again. What was open before never opens with it (ACS-4.1, 3).
    pub fn activate(&mut self, subject: &Subject) -> Result<(), Refused> {
        let person = self.person_mut(subject)?;
        if !std::mem::replace(&mut person.is_deactivated, false) {
            return Err(Refused::Person);
        }
        person.owes().closes = true;
        Ok(())
    }

    /// Remove `subject`, also an invitation that nobody used. Its name stays for the record (ACS-6.3).
    pub fn remove(&mut self, subject: &Subject) -> Result<(), Refused> {
        self.keep_one(|people| {
            let person = people.person_mut(subject)?;
            person.is_removed = true;
            person.mail = None;
            person.admission = None;
            person.passkeys.clear();
            person.owes().closes = true;
            Ok(())
        })
    }

    /// The provider was told everything of `subject`, as it was when `told` was read. What changed since
    /// then is still owed.
    pub fn settled(&mut self, told: &Person) {
        let found = self.people.iter_mut().find(|person| person.subject == told.subject);
        if let Some(person) = found.filter(|person| *person == told) {
            person.pending = None;
            person.differs = false;
        }
    }

    /// Whether the provider says something else of `subject` than this record, also when it was told.
    pub fn differs(&mut self, subject: &Subject, differs: bool) {
        let found = self.people.iter_mut().find(|person| person.subject == *subject);
        if let Some(person) = found {
            person.differs = differs;
        }
    }

    /// Put `person` in the place of what is remembered of it, or add it; `None` forgets a person that was
    /// never told to the provider. It is how a task does and undoes one change (ARC-2.3).
    pub fn put(&mut self, subject: &Subject, person: Option<Person>) {
        let position = self.people.iter().position(|known| known.subject == *subject);
        match (position, person) {
            (Some(position), Some(person)) => self.people[position] = person,
            (Some(position), None) => drop(self.people.remove(position)),
            (None, Some(person)) => self.people.push(person),
            (None, None) => {}
        }
    }

    /// Ask that the provider is told again what the record says of `subject`: an administrator confirmed
    /// that a difference is corrected (ACS-1.10).
    pub fn tell_again(&mut self, subject: &Subject) -> Result<(), Refused> {
        self.person_mut(subject)?.owes().closes = true;
        Ok(())
    }

    /// `subject` signed in at `instant`.
    pub fn signed_in(&mut self, subject: &Subject, instant: SystemTime) {
        if let Ok(person) = self.person_mut(subject) {
            person.signed_in = person.signed_in.max(Some(instant));
        }
    }

    /// The provider answers at another address, `issuer`, as the administrator `by` confirmed: until each
    /// person registers there, no passkey counts (ACS-6.5).
    pub fn change_address(&mut self, issuer: impl Into<String>, by: Subject) {
        self.issuer = issuer.into();
        self.readdressed_by = Some(by);
    }
}

/// Whether `text` is a mail address that every provider takes: one `@`, letters, digits and the usual signs before it,
/// and the name of a host after it.
fn is_mail_address(text: &str) -> bool {
    let Some((local, host)) = text.split_once('@') else {
        return false;
    };
    let is_sign = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.".contains(&byte);
    let is_whole =
        |text: &str| !text.is_empty() && !text.starts_with('.') && !text.ends_with('.') && !text.contains("..");
    let is_label = |label: &str| {
        let is_known = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        label.len() <= 63 && !label.starts_with('-') && !label.ends_with('-') && label.bytes().all(is_known)
    };
    text.len() <= 254
        && local.len() <= 64
        && is_whole(local)
        && local.bytes().all(is_sign)
        && is_whole(host)
        && host.contains('.')
        && host.split('.').all(is_label)
}

/// The name `text` without the spaces around it, when it is one.
fn valid_name(text: &str) -> Option<String> {
    let name = text.trim();
    let valid = !name.is_empty() && name.chars().count() <= LONGEST_NAME && !name.chars().any(char::is_control);
    valid.then(|| name.to_owned())
}

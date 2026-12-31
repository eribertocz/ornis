//! What the people ask of the administrators (ACS-3.3, ACS-3.8, ADM-5.1).

use crate::people::People;
use crate::person::{Person, Standing, Subject};
use crate::role::ProductRole;
use std::time::{Duration, SystemTime};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// How often the administrators are reviewed [Default].
pub const REVIEW_EVERY: Duration = Duration::from_secs(182 * DAY.as_secs());
/// How long an administrator may be without signing in [Default].
pub const ABSENT_AFTER: Duration = Duration::from_secs(90 * DAY.as_secs());
/// More active administrators than these are told.
pub const MANY: usize = 5;

/// Something that asks for an action, while it lasts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// No administrator can sign in.
    NoAdministrator,
    /// There is one active administrator and more than one person.
    SecondAdministrator,
    /// There are more than [`MANY`] active administrators: so many.
    ManyAdministrators(usize),
    /// Nobody reviewed who is an administrator for [`REVIEW_EVERY`].
    Review,
    /// This administrator has not signed in for [`ABSENT_AFTER`].
    AbsentAdministrator(Subject),
    /// This administrator registered again and waits for a confirmation (ACS-6.5).
    WaitingAdministrator(Subject),
    /// This person has only one passkey.
    SecondPasskey(Subject),
}

/// Whether `length` has passed since `since`. A clock that went back says nothing.
fn passed(since: SystemTime, length: Duration, now: SystemTime) -> bool {
    now.duration_since(since).is_ok_and(|elapsed| elapsed >= length)
}

impl People {
    /// What asks for an action at `now`.
    pub fn asked(&self, now: SystemTime) -> Vec<Asked> {
        let joined = |person: &&Person| person.standing != Standing::Invited;
        let people: Vec<&Person> = self.present().filter(joined).collect();
        let active = self.active_administrators();
        let mut asked = Vec::new();
        if active == 0 && !people.is_empty() {
            asked.push(Asked::NoAdministrator);
        }
        if active == 1 && people.len() > 1 && !self.wants_one_administrator {
            asked.push(Asked::SecondAdministrator);
        }
        if active > MANY {
            asked.push(Asked::ManyAdministrators(active));
        }
        let first = people.iter().map(|person| person.added).min();
        let reviewed = self.reviewed.or(first);
        if active > 0 && reviewed.is_some_and(|reviewed| passed(reviewed, REVIEW_EVERY, now)) {
            asked.push(Asked::Review);
        }
        for person in &people {
            let last = person.signed_in.unwrap_or(person.added);
            if person.holds(ProductRole::Administrator) && active > 1 && passed(last, ABSENT_AFTER, now) {
                asked.push(Asked::AbsentAdministrator(person.subject.clone()));
            }
            if person.waits {
                asked.push(Asked::WaitingAdministrator(person.subject.clone()));
            }
            if person.passkeys.len() == 1 && person.group().is_some() {
                asked.push(Asked::SecondPasskey(person.subject.clone()));
            }
        }
        asked
    }

    /// An administrator reviewed who is one (ACS-3.8).
    pub fn review(&mut self, now: SystemTime) {
        self.reviewed = Some(now);
    }

    /// An administrator marked a second one as "Not wanted" (ACS-3.3).
    pub const fn want_one_administrator(&mut self) {
        self.wants_one_administrator = true;
    }

    /// Whether an administrator does not want a second one.
    pub const fn wants_one_administrator(&self) -> bool {
        self.wants_one_administrator
    }

    /// The undo of that answer (ADM-1.12).
    pub const fn want_second_administrator(&mut self) {
        self.wants_one_administrator = false;
    }
}

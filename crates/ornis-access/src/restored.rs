//! What a restore takes from the people again (BKP-5.6): the people of the backup never have more than what was left to them
//! afterwards.

use crate::people::People;
use crate::person::{Person, Standing, Subject};
use crate::role::{Assignment, ProductRole};

/// What was taken from a person after the instant of the backup, as the record says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// The person was removed.
    Person,
    /// It was deactivated.
    Entry,
    /// It has this role now, after every change.
    Role(Assignment),
    /// This passkey of it was removed.
    Passkey(String),
}

impl Taken {
    fn take_from(&self, person: &mut Person) {
        match self {
            Self::Person => person.is_removed_now(),
            Self::Entry => person.is_deactivated_now(),
            // One that already has no more than that keeps what it has.
            Self::Role(left) if !person.role.only_adds(*left) => {
                let in_common = person.role.in_common(*left);
                // What was given after the backup is not given (BKP-5.12): with nothing in common nobody enters.
                person.role = in_common.unwrap_or(*left);
                person.waits &= left.holds(ProductRole::Administrator);
                person.owes().closes = true;
                if in_common.is_none() {
                    person.is_deactivated_now();
                }
            }
            Self::Role(_) => {}
            Self::Passkey(passkey) => {
                if person.knows(passkey) {
                    person.loses_passkey(passkey);
                }
            }
        }
    }
}

impl People {
    /// Take from each person what `taken` says, in its order. Who is not there, or was removed already, has nothing to lose.
    /// It may leave no active administrator (ACS-3.1): who asks for it looks at that before it keeps the result.
    pub fn take_again(&mut self, taken: &[(Subject, Taken)]) {
        for (subject, taken) in taken {
            if let Ok(person) = self.person_mut(subject) {
                taken.take_from(person);
            }
        }
    }

    /// Name `subject` an administrator, as the session that drives a restore does when nobody else would be left (BKP-5.6).
    /// It has to be somebody who can sign in: whether it is one now.
    pub fn name_after_restore(&mut self, subject: &Subject) -> bool {
        let issuer = self.issuer().to_owned();
        let Ok(person) = self.person_mut(subject) else {
            return false;
        };
        if person.is_deactivated || person.standing != Standing::Active {
            return false;
        }
        let audits = person.role.holds(ProductRole::Auditor);
        person.role = Assignment::new(ProductRole::Administrator, audits);
        person.waits = false;
        person.owes();
        person.passkeys.iter().any(|passkey| passkey.issuer == issuer)
    }
}

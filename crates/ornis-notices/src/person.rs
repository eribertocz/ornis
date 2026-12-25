//! Who a notice is for (NTC-1.2).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A person: the pair of ACS-1.3.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    /// The issuer of its identity.
    pub issuer: String,
    /// The subject given by that issuer.
    pub subject: String,
}

/// A product role (ACS-1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Views dashboards.
    Reader,
    /// Creates dashboards.
    Author,
    /// Manages the installation.
    Administrator,
    /// Reads the audit log.
    Auditor,
}

/// Who sees a notice.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Addressee {
    /// Everyone with this role.
    Role(Role),
    /// One person.
    Person(Person),
    /// Everyone with a role but one person, which it is about (ACS-3.7, ACS-3.8).
    Others {
        /// The role.
        role: Role,
        /// Who does not see it.
        except: Person,
    },
}

/// The person who looks at the notices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Viewer {
    /// Who it is.
    pub person: Person,
    /// Its roles now.
    pub roles: BTreeSet<Role>,
}

impl Viewer {
    /// Whether a notice for `addressee` is for this person.
    pub(crate) fn is(&self, addressee: &Addressee) -> bool {
        match addressee {
            Addressee::Role(role) => self.roles.contains(role),
            Addressee::Person(person) => self.person == *person,
            Addressee::Others { role, except } => self.roles.contains(role) && self.person != *except,
        }
    }
}

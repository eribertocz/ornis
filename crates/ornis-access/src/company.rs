//! The roles of a company provider (ACS-2.3, ACS-4.2, ACS-5): `ornis` reads them and changes nothing.

use crate::role::ProductRole;
use ornis_findings::Code;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, SystemTime};

/// How long the group of the administrators may be without a sign-in (ACS-5.3).
pub const NOBODY_AFTER: Duration = Duration::from_secs(90 * 24 * 60 * 60);

/// The person is not in the group of the administrators (ACS-5.2). Its link stays valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInGroup;

impl NotInGroup {
    /// Its code.
    pub const fn code(self) -> Code {
        Code::NotInGroup
    }
}

impl fmt::Display for NotInGroup {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the person is not in the group of the administrators")
    }
}

impl std::error::Error for NotInGroup {}

/// The group of the company that gives each role. That of Administrator is always there (ACS-2.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mapping {
    administrator: String,
    others: BTreeMap<ProductRole, String>,
}

impl Mapping {
    /// The mapping whose administrators are the group `administrator`, compared byte for byte.
    pub const fn new(administrator: String) -> Self {
        Self {
            administrator,
            others: BTreeMap::new(),
        }
    }

    /// The same, with `role` given by `group`.
    #[must_use]
    pub fn with(mut self, role: ProductRole, group: String) -> Self {
        if role == ProductRole::Administrator {
            self.administrator = group;
        } else {
            self.others.insert(role, group);
        }
        self
    }

    /// The group of `role`, when it has one.
    pub fn group(&self, role: ProductRole) -> Option<&str> {
        match role {
            ProductRole::Administrator => Some(&self.administrator),
            other => self.others.get(&other).map(String::as_str),
        }
    }

    /// The roles of a person whose token has `groups`; none without that claim (ACS-2.3). A group that
    /// is not in the mapping gives nothing (ACS-1.6).
    pub fn roles(&self, groups: Option<&[String]>) -> Vec<ProductRole> {
        let has = |role: &ProductRole| {
            let group = self.group(*role);
            group.is_some_and(|group| groups.is_some_and(|groups| groups.iter().any(|one| one == group)))
        };
        ProductRole::ALL.into_iter().filter(has).collect()
    }

    /// Whether a person whose token has `groups` may be the first administrator (ACS-5.2).
    pub fn admits_administrator(&self, groups: Option<&[String]>) -> Result<(), NotInGroup> {
        let roles = self.roles(groups);
        roles
            .contains(&ProductRole::Administrator)
            .then_some(())
            .ok_or(NotInGroup)
    }
}

/// The minutes within which a change made in the company provider takes effect (ACS-4.2): the lifetime of
/// an access token, rounded up. `None` when the token does not say it.
pub fn bound_in_minutes(issued: SystemTime, expires: SystemTime) -> Option<u64> {
    let lifetime = expires.duration_since(issued).ok()?;
    (!lifetime.is_zero()).then(|| lifetime.as_secs().div_ceil(60).max(1))
}

/// The document that remembers the last sign-in of an administrator of the company (ACS-5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LastAdministrator {
    /// When a member of the group last signed in.
    #[serde(with = "ornis_clock::instant")]
    pub signed_in: SystemTime,
    /// Whether the provider said that the group is empty.
    pub is_empty: bool,
}

impl LastAdministrator {
    /// Whether nobody of the group can be counted on at `now`: a severe notice.
    pub fn is_missing(&self, now: SystemTime) -> bool {
        let elapsed = now.duration_since(self.signed_in);
        self.is_empty || elapsed.is_ok_and(|elapsed| elapsed >= NOBODY_AFTER)
    }
}

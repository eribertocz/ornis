//! What an entry of a later version may hold that this one does not know (ADM-6.8): it is read,
//! shown and written back as it is, and no new entry can be made of it.

use crate::entry::{Action, Target};
use serde::de::Error;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;

/// What was done, as an entry says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EntryAction {
    /// An action of this version.
    Known(Action),
    /// The key of an action of a later version, which is what a person sees of it.
    Later(String),
}

impl EntryAction {
    /// The action, when this version knows it.
    pub const fn known(&self) -> Option<Action> {
        match self {
            Self::Known(action) => Some(*action),
            Self::Later(_) => None,
        }
    }
}

impl fmt::Display for EntryAction {
    /// The key of the action, whether this version knows it or not.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl From<Action> for EntryAction {
    fn from(action: Action) -> Self {
        Self::Known(action)
    }
}

/// What was changed, as an entry says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryTarget {
    /// The members that this version knows.
    pub known: Target,
    /// Those of a later version, by their names.
    pub later: BTreeMap<String, String>,
}

impl From<Target> for EntryTarget {
    fn from(known: Target) -> Self {
        Self {
            known,
            later: BTreeMap::new(),
        }
    }
}

impl Serialize for EntryTarget {
    /// Every member in the order of RFC 8785, that of the UTF-16 units of the names.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.later.is_empty() {
            return self.known.serialize(serializer);
        }
        let mut members = self.known.members();
        members.extend(self.later.iter().map(|(name, value)| (name.as_str(), value.clone())));
        members.sort_by(|(one, _), (other, _)| one.encode_utf16().cmp(other.encode_utf16()));
        let mut map = serializer.serialize_map(Some(members.len()))?;
        for (name, value) in &members {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for EntryTarget {
    /// Any object of texts, where a member that this version knows has a value that it may have.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut target = Self::from(Target::new());
        for (name, value) in BTreeMap::<String, String>::deserialize(deserializer)? {
            if let Some(later) = target.known.take(&name, value).map_err(D::Error::custom)? {
                target.later.insert(name, later);
            }
        }
        Ok(target)
    }
}

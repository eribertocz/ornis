//! What an entry of a later version may hold that this one does not know (ADM-6.8): it is read,
//! shown and written back as it is, and no new entry can be made of it.

use crate::entry::{Action, Target};
use serde::de::Error;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;

/// The longest key.
const LONGEST_KEY: usize = 64;

/// A name of a later version: 1 to 64 characters among `a` to `z`, `0` to `9`, `.` and `_`, so that
/// it can be shown and logged as it is (ADM-6.8).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct LaterKey(String);

impl LaterKey {
    /// The key.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LaterKey {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_');
        let is_key = (1..=LONGEST_KEY).contains(&name.len()) && name.bytes().all(allowed);
        is_key.then_some(Self(name)).ok_or("not a key")
    }
}

impl Borrow<str> for LaterKey {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// What was done, as an entry says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EntryAction {
    /// An action of this version.
    Known(Action),
    /// The key of an action of a later version, which is what a person sees of it.
    Later(LaterKey),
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
    /// Those of a later version, by their keys.
    pub later: BTreeMap<LaterKey, String>,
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
    /// Any object of texts, where a member that this version knows has a value that it may have, and
    /// the name of any other is a key.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut target = Self::from(Target::new());
        for (name, value) in BTreeMap::<String, String>::deserialize(deserializer)? {
            if let Some(later) = target.known.take(&name, value).map_err(D::Error::custom)? {
                target
                    .later
                    .insert(LaterKey::try_from(name).map_err(D::Error::custom)?, later);
            }
        }
        Ok(target)
    }
}

//! The text of an action, kept as its key.

use ornis_catalog::Key;
use serde::de::{Deserialize, Deserializer, Error};
use serde::ser::Serializer;

pub(crate) fn serialize<S: Serializer>(key: &Key, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(key.identifier())
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Key, D::Error> {
    let identifier = String::deserialize(deserializer)?;
    let key = Key::parse(&identifier).filter(|_| identifier.starts_with("console.record."));
    key.ok_or_else(|| D::Error::custom("not the text of an action"))
}

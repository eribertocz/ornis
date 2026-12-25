//! An instant that a document of an own domain may not have, as serde writes it.

use ornis_clock::instant::{read, written};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::time::SystemTime;

#[allow(clippy::ref_option, reason = "serde gives a reference to the field")]
pub fn serialize<S: Serializer>(instant: &Option<SystemTime>, serializer: S) -> Result<S::Ok, S::Error> {
    instant.map(written).serialize(serializer)
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<SystemTime>, D::Error> {
    let text: Option<String> = Option::deserialize(deserializer)?;
    let read = |text: String| read(&text).ok_or_else(|| de::Error::custom("not an instant"));
    text.map(read).transpose()
}

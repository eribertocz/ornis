//! The values that the helper added to a DNS server and did not delete yet (NET-3.7, PRC-7.13).

use crate::permission::Checked;
use ornis_durable::Version;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// The file of the values that were added and not deleted yet (PRC-7.13).
pub const CHALLENGES_FILE: &str = "challenges.json";

/// One value of a record.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Value {
    /// The server that has it: no other one deletes it.
    pub server: String,
    /// The zone of the record there.
    pub zone: String,
    /// The name of the record.
    pub record: String,
    /// What it holds.
    pub value: String,
}

/// A value and when it was written down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Written {
    /// The value.
    pub challenge: Value,
    /// The instant.
    #[serde(with = "ornis_clock::instant")]
    pub written: SystemTime,
}

/// The document of `challenges.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenges {
    /// The version of the document.
    pub version: Version<1>,
    /// The values.
    pub values: Vec<Written>,
}

impl Challenges {
    /// Whether `value` is one of them.
    pub fn has(&self, value: &Value) -> bool {
        self.values.iter().any(|written| written.challenge == *value)
    }
}

impl Value {
    /// `value` at `record`, as `permission` writes it.
    pub fn new(permission: &Checked, record: String, value: String) -> Self {
        Self {
            server: permission.server.to_string(),
            zone: permission.zone.as_str().to_owned(),
            record,
            value,
        }
    }

    /// Whether `permission` reaches it, with whatever key.
    pub fn is_of(&self, permission: &Checked) -> bool {
        self.server == permission.server.to_string() && self.zone == permission.zone.as_str()
    }
}

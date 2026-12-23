//! One entry of the record and its only written form, the canonical JSON of RFC 8785.

use crate::digest::EntryDigest;
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::collections::BTreeMap;
use std::time::SystemTime;

/// Who changed something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Actor {
    /// A person, by the pair of ACS-1.3.
    Person {
        /// The issuer of its identity.
        issuer: String,
        /// The subject given by that issuer.
        subject: String,
    },
    /// A program of the installation.
    Program(ProgramActor),
}

/// The actors that are not a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgramActor {
    /// `ornis` itself, as the schedule asks.
    Ornis,
    /// The rescue of ADM-5.
    Rescue,
}

impl Actor {
    /// `ornis` itself.
    pub const ORNIS: Self = Self::Program(ProgramActor::Ornis);
    /// The rescue.
    pub const RESCUE: Self = Self::Program(ProgramActor::Rescue);
}

/// What was done: the actions of the table of ADM-6, stable between versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// The role of a person changed.
    #[serde(rename = "role.changed")]
    RoleChanged,
    /// A person joined.
    #[serde(rename = "person.joined")]
    PersonJoined,
    /// Another row was installed.
    #[serde(rename = "upgrade")]
    Upgrade,
    /// A backup was made.
    #[serde(rename = "backup")]
    Backup,
    /// A backup was restored.
    #[serde(rename = "restore")]
    Restore,
    /// The rescue was used.
    #[serde(rename = "rescue")]
    Rescue,
    /// Who can reach the installation changed.
    #[serde(rename = "exposure.changed")]
    ExposureChanged,
    /// A key was replaced.
    #[serde(rename = "key.rotated")]
    KeyRotated,
    /// Something offered was marked "Not wanted".
    #[serde(rename = "choice.not_wanted")]
    ChoiceNotWanted,
    /// An interrupted task was finished or undone (PRC-7.2).
    #[serde(rename = "task.settled")]
    TaskSettled,
    /// An administrator reviewed an altered record (ADM-6.5).
    #[serde(rename = "record.reviewed")]
    RecordReviewed,
}

/// A member of the target, in byte order of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetMember {
    /// The issuer of the identity of a person.
    Issuer,
    /// A service, a key, a backup or a choice.
    Item,
    /// The new role or choice.
    New,
    /// The old role or choice.
    Old,
    /// How a task ended.
    Outcome,
    /// A role.
    Role,
    /// A row of the compatibility table.
    Row,
    /// The subject of a person.
    Subject,
}

/// How a task ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It ended without interruption.
    Done,
    /// It was interrupted, then finished.
    Finished,
    /// It failed or was interrupted, and was undone.
    Undone,
}

impl Outcome {
    /// The value of the member `outcome`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Finished => "finished",
            Self::Undone => "undone",
        }
    }
}

/// What was changed: identifiers only, never a secret or a business value (ADM-6.1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Target(BTreeMap<TargetMember, String>);

impl Target {
    /// A target with no member yet.
    pub const fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// The same target with `member` set to `value`.
    #[must_use]
    pub fn with(mut self, member: TargetMember, value: impl Into<String>) -> Self {
        self.0.insert(member, value.into());
        self
    }

    /// The value of `member`, if the target has it.
    pub fn get(&self, member: TargetMember) -> Option<&str> {
        self.0.get(&member).map(String::as_str)
    }
}

/// What is written of a change; the record adds the number, the instant and the chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEntry {
    /// Who changed it.
    pub actor: Actor,
    /// What was done.
    pub action: Action,
    /// What was changed.
    pub target: Target,
    /// The task or the request that changed it (ARC-4.1).
    pub task: TaskIdentifier,
}

/// One entry. Its fields are declared in the order of RFC 8785, that of their names; the written
/// form depends on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// What was done.
    pub action: Action,
    /// Who did it.
    pub actor: Actor,
    /// The number of the entry: 1, 2, 3, … without gaps.
    pub entry: u64,
    /// When it was written.
    #[serde(serialize_with = "write_instant", deserialize_with = "read_instant")]
    pub instant: SystemTime,
    /// The digest of the previous entry.
    pub previous: EntryDigest,
    /// What was changed.
    pub target: Target,
    /// The identifier of the task or the request.
    #[serde(serialize_with = "write_task", deserialize_with = "read_task")]
    pub task: TaskIdentifier,
}

impl Entry {
    /// The canonical form, without a line end: the fields in order, no space, and the escapes of
    /// RFC 8785, which are those of `serde_json`. The only number is a whole one.
    pub(crate) fn written(&self) -> Vec<u8> {
        // A structure of texts and one whole number always has a JSON form.
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// The entry that `line` writes, only in its canonical form.
    pub(crate) fn read(line: &[u8]) -> Option<Self> {
        let entry: Self = serde_json::from_slice(line).ok()?;
        (entry.written() == line).then_some(entry)
    }
}

fn write_instant<S: Serializer>(instant: &SystemTime, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&ornis_clock::instant::written(*instant))
}

fn read_instant<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SystemTime, D::Error> {
    let text = std::borrow::Cow::<str>::deserialize(deserializer)?;
    ornis_clock::instant::read(&text).ok_or_else(|| de::Error::custom("not an instant"))
}

fn write_task<S: Serializer>(task: &TaskIdentifier, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(task)
}

fn read_task<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TaskIdentifier, D::Error> {
    let text = std::borrow::Cow::<str>::deserialize(deserializer)?;
    TaskIdentifier::parse(&text).ok_or_else(|| de::Error::custom("not an identifier"))
}

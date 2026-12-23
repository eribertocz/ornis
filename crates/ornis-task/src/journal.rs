//! The journal (PRC-7.1): what the task is and how far it is, written before each step.

use ornis_clock::instant;
use ornis_durable::Version;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Actor, Outcome, Target};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::collections::BTreeMap;
use std::time::SystemTime;

/// The file of the journal; it exists only while a task is not settled.
pub const JOURNAL_FILE: &str = "task.json";
/// The file of the lock, always empty (ADM-7.1).
pub const LOCK_FILE: &str = "lock";

/// What an assistant needs to be built again: identifiers and choices, never a secret.
pub type Parameters = BTreeMap<String, String>;

/// How far a task is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Progress {
    /// Its preconditions are checked; nothing changed.
    Checking,
    /// The step at this position is being done.
    Applying {
        /// The position, from 0.
        step: usize,
    },
    /// The step at this position is being undone; those after it are.
    Undoing {
        /// The position, from 0.
        step: usize,
    },
    /// Every step is done, or undone; what is left is to record it.
    Settling {
        /// How it ended.
        #[serde(serialize_with = "write_outcome", deserialize_with = "read_outcome")]
        outcome: Outcome,
    },
}

/// The document of `task.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Journal {
    /// The version of the document.
    pub version: Version<1>,
    /// The identifier of the task.
    #[serde(serialize_with = "write_task", deserialize_with = "read_task")]
    pub task: TaskIdentifier,
    /// The identifier of its assistant.
    pub assistant: String,
    /// What the assistant is built from.
    pub parameters: Parameters,
    /// Who asked for it.
    pub actor: Actor,
    /// What the record says that it does.
    pub action: Action,
    /// What it changes.
    pub target: Target,
    /// When it should end.
    #[serde(serialize_with = "write_instant", deserialize_with = "read_instant")]
    pub expected_end: SystemTime,
    /// Whether a crash or a power cut interrupted it.
    pub interrupted: bool,
    /// How far it is.
    pub progress: Progress,
    /// How far the file says it is, once this program wrote it.
    #[serde(skip)]
    pub on_disk: Option<Progress>,
}

impl Journal {
    /// Whether a start that found the file now would finish the task instead of undoing it.
    pub fn would_be_finished(&self, finish_from: usize) -> bool {
        matches!(self.on_disk, Some(Progress::Applying { step }) if step >= finish_from)
    }
}

fn write_outcome<S: Serializer>(outcome: &Outcome, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(outcome.as_str())
}

fn read_outcome<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Outcome, D::Error> {
    let text = String::deserialize(deserializer)?;
    let known = [Outcome::Done, Outcome::Finished, Outcome::Undone];
    let found = known.into_iter().find(|outcome| outcome.as_str() == text);
    found.ok_or_else(|| de::Error::custom("not an outcome"))
}

fn write_task<S: Serializer>(task: &TaskIdentifier, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(task)
}

fn read_task<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TaskIdentifier, D::Error> {
    let text = String::deserialize(deserializer)?;
    TaskIdentifier::parse(&text).ok_or_else(|| de::Error::custom("not an identifier"))
}

fn write_instant<S: Serializer>(instant: &SystemTime, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&instant::written(*instant))
}

fn read_instant<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SystemTime, D::Error> {
    let text = String::deserialize(deserializer)?;
    instant::read(&text).ok_or_else(|| de::Error::custom("not an instant"))
}

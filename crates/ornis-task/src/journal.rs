//! The journal (PRC-7.1): what the task is and how far it is, written before each step.

use crate::assistant::Assistant;
use crate::failure::TaskError;
use ornis_durable::{DocumentError, Version};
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

/// How far a task is. A step is named by its identifier, never by its position (PRC-7.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Progress {
    /// Its preconditions are checked; nothing changed.
    Checking,
    /// This step is being done.
    Applying {
        /// Its identifier.
        step: String,
    },
    /// This step is being undone; those after it are.
    Undoing {
        /// Its identifier.
        step: String,
    },
    /// Every step is done, or undone; what is left is to record it.
    Settling {
        /// How it ended.
        outcome: Outcome,
    },
}

impl Progress {
    /// Whether it says that the step `identifier` began.
    pub fn is_of(&self, identifier: &str) -> bool {
        match self {
            Self::Applying { step } | Self::Undoing { step } => step == identifier,
            Self::Checking | Self::Settling { .. } => false,
        }
    }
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
    /// The identifiers of all its steps, in order (PRC-7.10).
    pub steps: Vec<String>,
    /// What the assistant is built from.
    pub parameters: Parameters,
    /// Who asked for it.
    pub actor: Actor,
    /// What the record says that it does.
    pub action: Action,
    /// What it changes.
    pub target: Target,
    /// When it should end.
    #[serde(with = "ornis_clock::instant")]
    pub expected_end: SystemTime,
    /// Whether a crash or a power cut interrupted it.
    pub interrupted: bool,
    /// How far it is.
    pub progress: Progress,
}

/// A task that the engine does: its journal, and what is on the disk of it.
#[derive(Clone)]
pub(crate) struct Task {
    /// The journal as it is or should be written.
    pub journal: Journal,
    /// Whether the hold is on the disk, written by this run of the program.
    pub held: bool,
    /// How many of its first steps are left to undo, once it is being undone.
    pub to_undo: usize,
    /// How far the file may say that the task is, after a power cut now. More than one while the
    /// last writes failed (PRC-7.7).
    possible: Vec<Progress>,
}

impl Task {
    /// A task whose `journal` was never written.
    pub const fn new(journal: Journal) -> Self {
        Self {
            journal,
            held: false,
            to_undo: 0,
            possible: Vec::new(),
        }
    }

    /// The task of the `journal` that a start found, which that start interrupted.
    pub fn found(mut journal: Journal) -> Self {
        journal.interrupted = true;
        Self::on_disk(journal)
    }

    /// The task of the `journal` that is on the disk.
    pub fn on_disk(journal: Journal) -> Self {
        let possible = vec![journal.progress.clone()];
        Self {
            possible,
            ..Self::new(journal)
        }
    }

    /// Whether `left`, a journal of the disk, is of this task, as this program left it.
    pub fn left(&self, left: &Journal) -> bool {
        left.task == self.journal.task && self.possible.contains(&left.progress)
    }

    /// The journal is on the disk.
    pub fn is_written(&mut self) {
        self.possible = vec![self.journal.progress.clone()];
    }

    /// The journal could not be written, and reading the file again gave `found`. Only the old
    /// content is a proof that the new one never came: the new one, when it is there, may still
    /// be lost by a power cut.
    pub fn is_not_written(&mut self, found: &Result<Option<Journal>, DocumentError>) {
        let new = &self.journal.progress;
        let old_is_there = match found {
            Ok(Some(found)) => found.progress != *new,
            Ok(None) => true,
            Err(_) => false,
        };
        if !old_is_there && !self.possible.contains(new) {
            self.possible.push(new.clone());
        }
    }

    /// The error of a task that is not settled.
    pub fn unsettled(&self) -> TaskError {
        TaskError::Unsettled {
            assistant: self.journal.assistant.clone(),
        }
    }

    /// Whether a start that found the file now might finish the task, or take it as done, instead
    /// of undoing it.
    pub fn may_be_finished(&self, assistant: &Assistant) -> bool {
        self.possible.iter().any(|progress| match progress {
            Progress::Checking | Progress::Undoing { .. } => false,
            Progress::Applying { step } => assistant.finishes(step),
            Progress::Settling { outcome } => *outcome != Outcome::Undone,
        })
    }
}

fn write_task<S: Serializer>(task: &TaskIdentifier, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(task)
}

fn read_task<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TaskIdentifier, D::Error> {
    let text = String::deserialize(deserializer)?;
    TaskIdentifier::parse(&text).ok_or_else(|| de::Error::custom("not an identifier"))
}

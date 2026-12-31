//! Why a task did not do what was asked.

use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_durable::DiskError;
use std::fmt;
use std::time::SystemTime;

/// Why a precondition is not met, or a step failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// An error of the catalog: what happened and the step that fixes it (EXP-1.3, EXP-4.1).
    Error(ErrorMessage),
    /// A disk has not the room that the task needs (PRC-8.3); shown as `task.no-room`.
    NoRoom {
        /// The code of the task, such as `ORN_BKP_SPACE`.
        code: Option<&'static str>,
        /// The bytes that the task needs.
        needed: u64,
        /// The bytes that are free.
        free: u64,
    },
    /// The disk failed or filled up.
    Disk(DiskError),
}

impl From<DiskError> for Failure {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

impl Failure {
    /// Whether a disk is the cause, so that the same may work later.
    pub(crate) const fn is_of_disk(&self) -> bool {
        matches!(self, Self::NoRoom { .. } | Self::Disk(_))
    }

    /// The key of the error in the catalog, when it has one.
    pub const fn key(&self) -> Option<ErrorKey> {
        match self {
            Self::Error(error) => Some(error.key()),
            Self::NoRoom { .. } | Self::Disk(DiskError::Full) => Some(ErrorKey::TASK_NO_ROOM),
            Self::Disk(_) => None,
        }
    }
}

/// The task that holds the lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    /// The identifier of its assistant, such as `backup`.
    pub assistant: String,
    /// When it should end.
    pub expected_end: SystemTime,
}

/// Why a task did not end as asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskError {
    /// Another task holds the lock (ADM-7.1, `ORN_ADM_BUSY`). Nothing changed.
    Busy(Running),
    /// Somebody holds the lock without a journal, such as the start of one service: it has no name and no expected end. Nothing
    /// changed, and the same works once the lock is free.
    Held,
    /// Preconditions are not met (EXP-1.3): every one of them. Nothing changed.
    Refused(Vec<Failure>),
    /// A step failed and the task was undone (EXP-3.3): the installation is as before.
    Undone(Failure),
    /// Two steps of the assistant have this identifier (PRC-7.10). Nothing was written.
    Repeated(&'static str),
    /// The task could not be undone completely (`task.unsettled`). Its journal and its hold stay.
    /// When the disk is the cause, the engine goes on once it works (PRC-8.5); otherwise the next
    /// start tries again.
    Unsettled {
        /// The identifier of the assistant of the task.
        assistant: String,
    },
    /// A step failed that can only be finished ([`Step::is_only_finished`](crate::Step::is_only_finished)), or that waits for a
    /// person ([`Step::waits_for_a_person`](crate::Step::waits_for_a_person)). Its journal and its hold stay, and the engine
    /// goes on with it until it ends.
    Unfinished {
        /// The identifier of the assistant of the task.
        assistant: String,
    },
    /// This file of the state folder, the journal or the hold, is damaged or of a version that
    /// this program does not know (PRC-7.6). It stays as it is.
    Unknown(&'static str),
    /// The state folder failed before anything changed.
    Disk(DiskError),
    /// The source of randomness gave no identifier. Nothing changed.
    Randomness,
}

impl From<DiskError> for TaskError {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Busy(_) | Self::Held => "another task holds the lock",
            Self::Refused(_) => "a precondition is not met",
            Self::Undone(_) => "a step failed and the task was undone",
            Self::Repeated(_) => "two steps of the assistant have the same identifier",
            Self::Unsettled { .. } => "the task could not be undone completely",
            Self::Unfinished { .. } => "the task goes on later",
            Self::Unknown(_) => "a file of the state folder is damaged or of an unknown version",
            Self::Disk(_) => "the state folder failed",
            Self::Randomness => "no identifier could be drawn",
        })
    }
}

impl std::error::Error for TaskError {}

//! The state folder (PRC-7.4): what `ornis` remembers between two starts.

use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_clock::Clock;
use ornis_durable::{Disk, DocumentError, FileName, Lock};
use ornis_findings::Code;
use ornis_notices::{Board, Cause, NOTICES_FILE};
use ornis_record::Record;
use ornis_schedule::{Memory, SCHEDULE_FILE};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The file whose lock `ornis run` holds while it lives, always empty (PRC-7.6).
pub const RUN_LOCK_FILE: &str = "run.lock";

/// Why the state folder cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateError {
    /// It is missing, full, or closed to the account of `ornis`.
    Unusable,
    /// This file of it is damaged or of a version that this program does not know.
    Unknown(&'static str),
    /// Another `ornis` uses it (PRC-7.6).
    AlreadyRunning,
}

impl StateError {
    /// What a person reads, for the state folder `folder`.
    pub fn message(self, folder: &Path) -> ErrorMessage {
        let error = |key, code: Code| ErrorMessage::new(key, Some(code.as_str()));
        let folder = folder.display().to_string();
        match self {
            Self::Unusable => error(ErrorKey::STATE_UNUSABLE, Code::StateUnusable).with("folder", folder),
            Self::Unknown(file) => error(ErrorKey::STATE_UNKNOWN, Code::StateUnknown).with("file", file),
            Self::AlreadyRunning => error(ErrorKey::ALREADY_RUNNING, Code::AlreadyRunning).with("folder", folder),
        }
    }
}

/// The error of the document `file`.
fn of_document(file: &'static str) -> impl Fn(DocumentError) -> StateError {
    move |error| match error {
        DocumentError::Disk(_) => StateError::Unusable,
        DocumentError::Format => StateError::Unknown(file),
    }
}

/// The state of the installation, read at the start.
pub struct State {
    /// The folder.
    pub disk: Arc<dyn Disk>,
    /// The record (ADM-6).
    pub record: Arc<Mutex<Record>>,
    /// The notices (NTC).
    pub board: Board,
    /// What the schedule remembers (PRC-4).
    pub memory: Memory,
    /// The proof that no other `ornis` uses the folder, kept until this one ends (PRC-7.6).
    _alone: Lock,
}

impl State {
    /// Take the folder `disk` for this program alone, close it to every other account (PRC-7.4),
    /// then read it. An altered record goes on, with its severe notice kept before
    /// anything else is written (ADM-6.5).
    pub fn open(disk: Arc<dyn Disk>, clock: &dyn Clock) -> Result<Self, StateError> {
        let file = FileName::new(RUN_LOCK_FILE).ok_or(StateError::Unusable)?;
        let alone = disk.lock(&file).map_err(|_| StateError::Unusable)?;
        let alone = alone.ok_or(StateError::AlreadyRunning)?;
        disk.keep_private().map_err(|_| StateError::Unusable)?;
        let mut board = Board::read(disk.as_ref()).map_err(of_document(NOTICES_FILE))?;
        let memory = Memory::read(disk.as_ref()).map_err(of_document(SCHEDULE_FILE))?;
        let (record, examination) = Record::open(disk.clone()).map_err(|_| StateError::Unusable)?;
        if let Some(entry) = examination.altered {
            board.found(Cause::RecordAltered { entry }, clock.now());
            board.keep(disk.as_ref()).map_err(of_document(NOTICES_FILE))?;
        }
        Ok(Self {
            disk,
            record: Arc::new(Mutex::new(record)),
            board,
            memory,
            _alone: alone,
        })
    }
}

//! The state folder (PRC-7.4): what `ornis` remembers between two starts.

use crate::backup::BACKUPS_FILE;
use crate::domain::{ORDERS_FILE, Orders};
use crate::identity::LAST_ADMINISTRATOR_FILE;
use crate::pause::{PAUSE_FILE, paused};
use crate::seals::{STAMPS_FILE, altered_by_a_stamp};
use ornis_access::PEOPLE_FILE;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_clock::Clock;
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Lock};
use ornis_findings::Code;
use ornis_notices::{Board, Cause, NOTICES_FILE};
use ornis_one_time_link::LINKS_FILE;
use ornis_record::{HEAD_FILE, RECORD_FILE, Record};
use ornis_schedule::{Memory, SCHEDULE_FILE};
use ornis_task::{HOLD_FILE, JOURNAL_FILE, LOCK_FILE, RESERVE_FILE};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The file whose lock `ornis run` holds while it lives, always empty (PRC-7.6).
pub const RUN_LOCK_FILE: &str = "run.lock";

/// Every file of the state folder (PRC-7.4).
const FILES: [&str; 16] = [
    BACKUPS_FILE,
    HEAD_FILE,
    HOLD_FILE,
    JOURNAL_FILE,
    LAST_ADMINISTRATOR_FILE,
    LINKS_FILE,
    LOCK_FILE,
    NOTICES_FILE,
    ORDERS_FILE,
    PAUSE_FILE,
    PEOPLE_FILE,
    RECORD_FILE,
    RESERVE_FILE,
    RUN_LOCK_FILE,
    SCHEDULE_FILE,
    STAMPS_FILE,
];

/// The files that say that a folder is one of `ornis` (PRC-7.11).
const OWN: [&str; 2] = [RUN_LOCK_FILE, RECORD_FILE];

/// Why the state folder cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateError {
    /// It is missing, full, closed to the account of `ornis`, or not a folder of `ornis`.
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

/// Whether `ornis` may take the folder `disk` as its own: an empty one, or one that it already used
/// (PRC-7.11).
fn is_own(disk: &dyn Disk) -> Result<bool, DiskError> {
    let files = disk.files()?;
    let used = files.iter().any(|(name, _)| OWN.contains(&name.as_str()));
    Ok(used || disk.is_empty()?)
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
    /// What is left of the orders of certificates (PRC-7.13).
    pub orders: Orders,
    /// The proof that no other `ornis` uses the folder, kept until this one ends (PRC-7.6).
    _alone: Lock,
}

impl State {
    /// Take the folder `disk` for this program alone, if it is one of `ornis`, close it and its files
    /// to every other account (PRC-7.4), then read it. An altered record goes on, with its severe notice kept before
    /// anything else is written (ADM-6.5).
    pub fn open(disk: Arc<dyn Disk>, clock: &dyn Clock) -> Result<Self, StateError> {
        if !is_own(disk.as_ref()).map_err(|_| StateError::Unusable)? {
            return Err(StateError::Unusable);
        }
        let file = FileName::new(RUN_LOCK_FILE).ok_or(StateError::Unusable)?;
        let alone = disk.lock(&file).map_err(|_| StateError::Unusable)?;
        let alone = alone.ok_or(StateError::AlreadyRunning)?;
        let files: Vec<FileName> = FILES.into_iter().filter_map(FileName::new).collect();
        disk.keep_private(&files).map_err(|_| StateError::Unusable)?;
        let mut board = Board::read(disk.as_ref()).map_err(of_document(NOTICES_FILE))?;
        let memory = Memory::read(disk.as_ref()).map_err(of_document(SCHEDULE_FILE))?;
        // One that cannot be read holds every service: a person has to know it.
        paused(disk.as_ref()).map_err(of_document(PAUSE_FILE))?;
        let orders = Orders::read(disk.as_ref()).map_err(of_document(ORDERS_FILE))?;
        let (record, examination) = Record::open(disk.clone()).map_err(|_| StateError::Unusable)?;
        // A record that was written again has a right chain: what was signed outside says it (BKP-4.7).
        let of_a_stamp = altered_by_a_stamp(&record, &disk).map_err(|_| StateError::Unusable)?;
        if let Some(entry) = examination.altered.into_iter().chain(of_a_stamp).min() {
            board.found(Cause::RecordAltered { entry }, clock.now());
            board.keep(disk.as_ref()).map_err(of_document(NOTICES_FILE))?;
        }
        if board.told().is_none() {
            // From here on, what the record says is told (ACS-3.7). On a full disk it is kept with the first notice.
            board.tell_up_to(record.head().0);
            let _kept = board.keep(disk.as_ref());
        }
        Ok(Self {
            disk,
            record: Arc::new(Mutex::new(record)),
            board,
            memory,
            orders,
            _alone: alone,
        })
    }
}

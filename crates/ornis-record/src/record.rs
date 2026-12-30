//! The file of the record: opened, checked and extended, never changed.

use crate::digest::{EntryDigest, RunningDigest};
use crate::entry::{Action, Entry, NewEntry};
use crate::examination::{Ending, Examination, Reading, examine};
use crate::head::Head;
use crate::outside::{Outside, first_unlike};
use ornis_clock::Clock;
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Sync, read_document, replace_document};
use ornis_random::TaskIdentifier;
use std::fmt;
use std::io::{BufRead, BufReader};
use std::sync::Arc;

/// The file of the record.
pub const RECORD_FILE: &str = "record.jsonl";
/// The file of its head.
pub const HEAD_FILE: &str = "record-head.json";

/// Why the record could not be read or extended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordError(pub DiskError);

impl From<DiskError> for RecordError {
    fn from(error: DiskError) -> Self {
        Self(error)
    }
}

impl fmt::Display for RecordError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the record cannot be used: {}", self.0)
    }
}

impl std::error::Error for RecordError {}

/// The record of one installation. It can only be read and extended: nothing here edits or
/// removes an entry (ADM-6.3).
pub struct Record {
    disk: Arc<dyn Disk>,
    file: FileName,
    head_file: FileName,
    entries: u64,
    head: EntryDigest,
    /// The digest of every byte of the file, which a review holds (ADM-6.6).
    bytes: RunningDigest,
    length: u64,
    /// A failed write may have left the beginning of an entry at the end of the file.
    unfinished: bool,
    /// The file of the head is one entry behind.
    head_behind: bool,
    last_task: Option<(Action, TaskIdentifier)>,
}

impl Record {
    /// Open the record of the folder `disk`, created with its first entry, and check it. An
    /// altered record is opened too, and goes on after its last entry (ADM-6.5): the caller keeps
    /// the notice of the alteration before it writes, because the next entry replaces the head.
    pub fn open(disk: Arc<dyn Disk>) -> Result<(Self, Examination), RecordError> {
        let name = |text| FileName::new(text).ok_or(DiskError::Refused);
        let (file, head_file) = (name(RECORD_FILE)?, name(HEAD_FILE)?);
        let stored = match read_document::<Head>(disk.as_ref(), &head_file) {
            Ok(stored) => stored,
            // The head is replaced whole: one that cannot be read was altered.
            Err(DocumentError::Format) => Some(Head::UNREADABLE),
            Err(DocumentError::Disk(error)) => return Err(error.into()),
        };
        let reading = match disk.reader(&file)? {
            Some(reader) => examine(reader, stored),
            None => examine(std::io::empty(), stored),
        };
        let reading = reading.map_err(DiskError::from)?;
        let mut record = Self {
            disk,
            file,
            head_file,
            entries: reading.examination.entries,
            head: reading.head,
            bytes: reading.bytes.clone(),
            length: reading.length,
            unfinished: false,
            head_behind: stored.unwrap_or(Head::EMPTY).entries != reading.examination.entries,
            last_task: reading.last_task,
        };
        record.end_line(&reading)?;
        Ok((record, reading.examination))
    }

    /// Bring the end of the file to a line end.
    fn end_line(&mut self, reading: &Reading) -> Result<(), DiskError> {
        match reading.ending {
            Ending::Whole => Ok(()),
            Ending::Cut(length) => self.disk.truncate(&self.file, length),
            Ending::LineEnd => {
                self.disk.append(&self.file, b"\n", Sync::Durable)?;
                self.length += 1;
                Ok(())
            }
        }
    }

    /// Write one entry, durable when it returns. When it fails, the record is as before: the
    /// caller may write the same entry again. The record itself gives a review the digest of the
    /// bytes that it covers (ADM-6.6).
    pub fn append(&mut self, clock: &dyn Clock, new: NewEntry) -> Result<(), RecordError> {
        if self.unfinished {
            self.disk.truncate(&self.file, self.length)?;
            self.unfinished = false;
        }
        if self.head_behind {
            self.replace_head()?;
        }
        let last_task = new.target.outcome().map(|_| (new.action, new.task));
        let before = (new.action == Action::RecordReviewed).then(|| self.bytes.now());
        let mut line = Entry {
            action: new.action.into(),
            actor: new.actor,
            entry: self.entries.saturating_add(1),
            instant: clock.now(),
            previous: self.head,
            target: new.target.with_before(before).into(),
            task: new.task,
        }
        .written();
        let digest = EntryDigest::of(&line);
        line.push(b'\n');
        if let Err(error) = self.disk.append(&self.file, &line, Sync::Durable) {
            let existed = self.length > 0 || self.disk.reader(&self.file).is_ok_and(|file| file.is_some());
            self.unfinished = existed && self.disk.truncate(&self.file, self.length).is_err();
            return Err(error.into());
        }
        self.entries = self.entries.saturating_add(1);
        self.head = digest;
        self.bytes.take(&line);
        self.length += line.len() as u64;
        self.last_task = last_task;
        // The entry is written: a head that could not follow it is replaced before the next one,
        // and at the next start one entry more is no alteration (ADM-6.4).
        self.head_behind = true;
        let _behind = self.replace_head();
        Ok(())
    }

    fn replace_head(&mut self) -> Result<(), DiskError> {
        let head = Head::new(self.entries, self.head);
        match replace_document(self.disk.as_ref(), &self.head_file, &head) {
            Err(DocumentError::Disk(error)) => Err(error),
            Ok(()) | Err(DocumentError::Format) => {
                self.head_behind = false;
                Ok(())
            }
        }
    }

    /// The number of the last entry and its digest, which the seals stamp (BKP-4.3).
    pub const fn head(&self) -> (u64, EntryDigest) {
        (self.entries, self.head)
    }

    /// The first entry that is not as one of `known`, what somebody outside of the computer signed: the record was altered,
    /// although its chain is right (ADM-6.5, BKP-4.7).
    pub fn first_unlike(&self, known: &[Outside]) -> Result<Option<u64>, RecordError> {
        if known.is_empty() {
            return Ok(None);
        }
        let reader = self.disk.reader(&self.file)?;
        let reader = reader.unwrap_or_else(|| Box::new(std::io::empty()));
        Ok(first_unlike(reader, known).map_err(DiskError::from)?)
    }

    /// Whether the last entry says how `action` of the task `task` ended: a task that was interrupted just
    /// after its entry does not write it twice. The entry of what was only asked has no outcome (BKP-5.7).
    pub fn ends_with(&self, action: Action, task: TaskIdentifier) -> bool {
        self.last_task == Some((action, task))
    }

    /// At most `count` entries, from the line `first` on, the number of an entry being that of its
    /// line (ADM-6.6). Lines that are no entry are left out.
    pub fn read(&self, first: u64, count: usize) -> Result<Vec<Entry>, RecordError> {
        let Some(reader) = self.disk.reader(&self.file)? else {
            return Ok(Vec::new());
        };
        let mut entries = Vec::new();
        for (number, line) in (1..).zip(BufReader::new(reader).split(b'\n')) {
            if entries.len() == count {
                break;
            }
            let line = line.map_err(DiskError::from)?;
            entries.extend(Entry::read(&line).filter(|_| number >= first));
        }
        Ok(entries)
    }
}

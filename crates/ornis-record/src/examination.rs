//! The check of the chain (ADM-6.2, ADM-6.4), as a pure function over the bytes of the record.

use crate::digest::EntryDigest;
use crate::entry::{Action, Entry};
use crate::head::Head;
use ornis_random::TaskIdentifier;
use std::io::{BufRead, BufReader, Read};

/// What the check of the record found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Examination {
    /// The number of the last entry, 0 when there is none.
    pub entries: u64,
    /// The first entry that fails, when the record was altered and no administrator reviewed it
    /// since (ADM-6.5).
    pub altered: Option<u64>,
}

/// What the end of the file needs before another entry is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    /// Nothing: it is empty or ends with a line end.
    Whole,
    /// The line end that a power cut left out, or that someone removed.
    LineEnd,
    /// The file must be cut here: what follows is the beginning of an entry that a power cut
    /// interrupted, so nobody was told that it was written.
    Cut(u64),
}

/// The state of the file, from which the next entry goes on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading {
    pub examination: Examination,
    pub head: EntryDigest,
    pub length: u64,
    pub ending: Ending,
    pub last_task: Option<(Action, TaskIdentifier)>,
}

/// The walk over the lines.
struct Walk {
    stored: Option<Head>,
    entries: u64,
    head: EntryDigest,
    altered: Option<u64>,
    last_task: Option<(Action, TaskIdentifier)>,
}

impl Walk {
    fn fail(&mut self, entry: u64) {
        self.altered = self.altered.or(Some(entry));
    }

    /// Whether `entry` is the next one of the chain.
    fn continues(&self, entry: &Entry) -> bool {
        Some(entry.entry) == self.entries.checked_add(1) && entry.previous == self.head
    }

    /// Take the next line, whatever it holds.
    fn take(&mut self, line: &[u8]) {
        let expected = self.entries.saturating_add(1);
        let entry = Entry::read(line);
        match &entry {
            Some(entry) if self.continues(entry) => {
                if entry.action == Action::RecordReviewed {
                    self.altered = None;
                }
            }
            _ => self.fail(expected),
        }
        // The next entry is compared with this line as it is, so that one change is one failure.
        self.entries = entry.as_ref().map_or(expected, |entry| entry.entry);
        self.head = EntryDigest::of(line);
        self.last_task = entry.map(|entry| (entry.action, entry.task));
        let stored = self.stored.filter(|stored| stored.entries == self.entries);
        if stored.is_some_and(|stored| stored.head != self.head) {
            self.fail(self.entries);
        }
    }

    /// Compare the end of the record with its stored head (ADM-6.4): one entry more is a power
    /// cut between both writes.
    fn finish(&mut self) {
        let stored = self.stored.unwrap_or(Head::EMPTY);
        if stored.entries > self.entries {
            self.fail(self.entries.saturating_add(1));
        } else if stored.entries.saturating_add(1) < self.entries {
            self.fail(stored.entries + 1);
        }
    }
}

/// Read the whole record from `reader` and compare it with the `stored` head. The memory it
/// needs is that of the longest line.
pub(crate) fn examine(reader: impl Read, stored: Option<Head>) -> std::io::Result<Reading> {
    let mut reader = BufReader::with_capacity(1 << 16, reader);
    let mut walk = Walk {
        stored,
        entries: 0,
        head: EntryDigest::NONE,
        altered: None,
        last_task: None,
    };
    let mut length = 0;
    let mut ending = Ending::Whole;
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)? as u64;
        if read == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        } else {
            // Without a line end: the last entry the head knows, or one that is complete, stays.
            let told = stored.is_some_and(|stored| stored.entries > walk.entries);
            let whole = Entry::read(&line).is_some_and(|entry| walk.continues(&entry));
            if !told && !whole {
                ending = Ending::Cut(length);
                break;
            }
            ending = Ending::LineEnd;
        }
        walk.take(&line);
        length += read;
    }
    walk.finish();
    Ok(Reading {
        examination: Examination {
            entries: walk.entries,
            altered: walk.altered,
        },
        head: walk.head,
        length,
        ending,
        last_task: walk.last_task,
    })
}

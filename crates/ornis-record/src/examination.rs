//! The check of the chain (ADM-6.2, ADM-6.4 to ADM-6.7), as a pure function over the bytes of the record.

use crate::digest::{EntryDigest, RunningDigest};
use crate::entry::{Action, Entry};
use crate::head::Head;
use ornis_random::TaskIdentifier;
use std::io::{BufRead, BufReader, Read};

/// What the check of the record found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Examination {
    /// The number of the last entry, that of its line; 0 when there is none.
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
pub(crate) struct Reading {
    pub examination: Examination,
    pub head: EntryDigest,
    /// The digest of every byte, the line end that is missing included.
    pub bytes: RunningDigest,
    pub length: u64,
    pub ending: Ending,
    pub last_task: Option<(Action, TaskIdentifier)>,
}

/// The walk over the lines.
struct Walk {
    stored: Option<Head>,
    entries: u64,
    head: EntryDigest,
    bytes: RunningDigest,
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

    /// Take the next line, whatever it holds. Its number is that of the line: what an altered line
    /// states is never used to count (ADM-6.6).
    fn take(&mut self, line: &[u8]) {
        let number = self.entries.saturating_add(1);
        let entry = Entry::read(line);
        match &entry {
            Some(entry) if self.continues(entry) => {
                if entry.action.known() == Some(Action::RecordReviewed) {
                    self.review(entry, number);
                }
            }
            _ => self.fail(number),
        }
        self.entries = number;
        // The next entry is compared with this line as it is, so that one change is one failure.
        self.head = EntryDigest::of(line);
        self.bytes.take(line);
        self.bytes.take(b"\n");
        // Without an outcome it says only what was asked.
        self.last_task = entry.and_then(|entry| {
            entry.target.known.outcome()?;
            Some((entry.action.known()?, entry.task))
        });
        let stored = self.stored.filter(|stored| stored.entries == self.entries);
        if stored.is_some_and(|stored| stored.head != self.head) {
            self.fail(self.entries);
        }
    }

    /// Take a review that continues the chain: it clears what was found before it while no byte
    /// before it changed since, and otherwise it is one more alteration (ADM-6.6).
    fn review(&mut self, entry: &Entry, number: u64) {
        if entry.target.known.before() == Some(self.bytes.now()) {
            self.altered = None;
        } else {
            self.fail(number);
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
        bytes: RunningDigest::new(),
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
            // A power cut leaves the beginning of an entry, which is removed (ADM-6.7). A complete
            // one stays, and so does one that the head knows: each is checked as any other.
            let told = stored.is_some_and(|stored| stored.entries > walk.entries);
            if !told && !Entry::is_complete(&line) {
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
        bytes: walk.bytes,
        length,
        ending,
        last_task: walk.last_task,
    })
}

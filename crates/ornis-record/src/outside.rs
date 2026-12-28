//! The comparison of the record with what is proved outside of it (BKP-4.7): a record that was written again has a right chain,
//! and another digest than the one that was stamped.

use crate::digest::{EntryDigest, RunningDigest};
use crate::entry::{Action, Entry};
use std::io::{BufRead, BufReader, Read};
use std::time::SystemTime;

/// An entry that existed with this digest at an instant, as somebody outside of the computer signed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outside {
    /// The number of the entry.
    pub entry: u64,
    /// Its digest.
    pub head: EntryDigest,
    /// When it was signed.
    pub instant: SystemTime,
}

/// The first entry of the record `reader` that is not as one of `known`. What was signed before the last review that covers
/// every byte before it was seen by an administrator then (ADM-6.6), and does not count.
pub(crate) fn first_unlike(reader: impl Read, known: &[Outside]) -> std::io::Result<Option<u64>> {
    let mut bytes = RunningDigest::new();
    let (mut entries, mut reviewed) = (0, None);
    let mut unlike: Vec<Outside> = known.to_vec();
    for line in BufReader::new(reader).split(b'\n') {
        let line = line?;
        entries += 1;
        let digest = EntryDigest::of(&line);
        unlike.retain(|known| known.entry != entries || known.head != digest);
        let entry = Entry::read(&line).filter(|entry| entry.action.known() == Some(Action::RecordReviewed));
        if let Some(review) = entry.filter(|review| review.target.known.before() == Some(bytes.now())) {
            reviewed = Some(review.instant);
        }
        bytes.take(&line);
        bytes.take(b"\n");
    }
    let counts = |known: &&Outside| reviewed.is_none_or(|reviewed| known.instant > reviewed);
    let first = unlike.iter().filter(counts).map(|known| known.entry).min();
    // One that is not there any more is seen after the last one.
    Ok(first.map(|first| first.min(entries + 1)))
}

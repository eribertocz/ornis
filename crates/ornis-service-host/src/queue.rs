//! What stands between the module, which never waits, and the disk, which may be slow or full
//! (PRC-8.6).

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// The most bytes that wait for the disk: 4 MiB. The lines that come then are lost.
pub const QUEUE_LIMIT: usize = 4 << 20;
/// The most bytes that are written at once.
const BATCH: usize = 256 * 1024;

#[derive(Debug, Default)]
struct Waiting {
    lines: VecDeque<Vec<u8>>,
    bytes: usize,
    lost: u64,
    ended: bool,
}

/// What is to be written now.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Batch {
    /// How many lines were lost since the last time that a batch said so, before these.
    pub lost: u64,
    /// The lines together.
    pub bytes: Vec<u8>,
    /// How many they are.
    pub lines: u64,
}

/// The lines that wait for the disk.
#[derive(Debug, Default)]
pub struct LineQueue {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

impl LineQueue {
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Put one line at the end, without waiting. Without room for it, it is lost and counted.
    pub fn put(&self, line: Vec<u8>) {
        let mut waiting = self.waiting();
        if waiting.bytes + line.len() > QUEUE_LIMIT {
            waiting.lost += 1;
        } else {
            waiting.bytes += line.len();
            waiting.lines.push_back(line);
        }
        self.changed.notify_one();
    }

    /// Count lines that could not be written.
    pub fn lose(&self, lines: u64) {
        self.waiting().lost += lines;
    }

    /// No more lines come.
    pub fn end(&self) {
        self.waiting().ended = true;
        self.changed.notify_one();
    }

    /// Wait for the next batch; `None` once it has ended and nothing is left.
    pub fn next(&self) -> Option<Batch> {
        let empty = |waiting: &mut Waiting| waiting.lines.is_empty() && !waiting.ended;
        let waiting = self.changed.wait_while(self.waiting(), empty);
        let mut waiting = waiting.unwrap_or_else(PoisonError::into_inner);
        if waiting.lines.is_empty() && waiting.lost == 0 {
            return None;
        }
        let mut batch = Batch {
            lost: std::mem::take(&mut waiting.lost),
            ..Batch::default()
        };
        let used = &mut batch.bytes;
        while let Some(line) = waiting
            .lines
            .pop_front_if(|line| used.is_empty() || used.len() + line.len() <= BATCH)
        {
            waiting.bytes -= line.len();
            used.extend_from_slice(&line);
            batch.lines += 1;
        }
        Some(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prc_8_6_a_line_without_room_is_counted_and_never_waits() {
        let queue = LineQueue::default();
        let line = vec![b'x'; QUEUE_LIMIT / 4];
        for _ in 0..7 {
            queue.put(line.clone());
        }
        queue.end();
        let batches: Vec<Batch> = std::iter::from_fn(|| queue.next()).collect();
        assert_eq!(batches.iter().map(|batch| batch.lines).sum::<u64>(), 4);
        assert_eq!(batches.iter().map(|batch| batch.lost).collect::<Vec<_>>(), [3, 0, 0, 0]);
    }

    #[test]
    fn prc_8_6_lines_lost_at_the_very_end_are_still_told() {
        let queue = LineQueue::default();
        queue.lose(2);
        queue.end();
        let last = Batch {
            lost: 2,
            ..Batch::default()
        };
        assert_eq!((queue.next(), queue.next()), (Some(last), None));
    }
}

//! The logs that `ornis` keeps of each service (PRC-8.1): a bounded room, the oldest lines
//! deleted first.

use crate::disk::{Disk, DiskError, FileName, Sync};
use std::collections::VecDeque;

/// The room of the logs of one service: 200 MB (PRC-8.1).
pub const SERVICE_LOG_LIMIT: u64 = 200_000_000;

/// The files a full log is divided into: the oldest one is what is deleted at once.
const PARTS: u64 = 20;

/// The kept log of one service: files `<service>-<number>.jsonl` of one folder.
pub struct KeptLogs<'disk> {
    disk: &'disk dyn Disk,
    service: String,
    limit: u64,
    files: VecDeque<(u64, u64)>,
}

impl<'disk> KeptLogs<'disk> {
    /// The log of `service` in the folder `disk`, of at most `limit` bytes. What an earlier run
    /// kept is counted, and shortened if the limit is now lower.
    pub fn open(disk: &'disk dyn Disk, service: &str, limit: u64) -> Result<Self, DiskError> {
        let prefix = format!("{service}-");
        let number = |name: &FileName| {
            let rest = name.as_str().strip_prefix(&prefix)?.strip_suffix(".jsonl")?;
            (rest.len() == 12).then(|| rest.parse::<u64>().ok()).flatten()
        };
        let files = disk.files()?;
        let files = files
            .iter()
            .filter_map(|(name, size)| Some((number(name)?, *size)))
            .collect();
        let mut log = Self {
            disk,
            service: service.to_owned(),
            limit,
            files,
        };
        log.make_room(0)?;
        Ok(log)
    }

    /// Keep `lines`, whole lines with their line ends. What alone is over the limit is refused.
    pub fn keep(&mut self, lines: &[u8]) -> Result<(), DiskError> {
        let size = lines.len() as u64;
        if size > self.limit {
            return Err(DiskError::Full);
        }
        self.make_room(size)?;
        let number = match self.files.back() {
            Some((number, used)) if used + size <= self.limit / PARTS => *number,
            Some((number, _)) => number + 1,
            None => 1,
        };
        if self.files.back().is_none_or(|(last, _)| *last != number) {
            self.files.push_back((number, 0));
        }
        self.disk.append(&self.name(number)?, lines, Sync::Later)?;
        if let Some((_, used)) = self.files.back_mut() {
            *used += size;
        }
        Ok(())
    }

    /// The bytes kept now.
    pub fn size(&self) -> u64 {
        self.files.iter().map(|(_, size)| size).sum()
    }

    /// Delete the oldest files until `size` more bytes fit.
    fn make_room(&mut self, size: u64) -> Result<(), DiskError> {
        while self.size() + size > self.limit {
            let Some((oldest, _)) = self.files.front() else {
                break;
            };
            self.disk.remove(&self.name(*oldest)?)?;
            self.files.pop_front();
        }
        Ok(())
    }

    fn name(&self, number: u64) -> Result<FileName, DiskError> {
        let name = format!("{}-{number:012}.jsonl", self.service);
        FileName::new(&name).ok_or(DiskError::Refused)
    }
}

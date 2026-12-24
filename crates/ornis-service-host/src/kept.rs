//! The log of a service on the disk (PRC-8.1, PRC-8.6).

use crate::lines::each_line;
use crate::queue::{Batch, LineQueue};
use ornis_catalog::{LogKey, log_message};
use ornis_clock::{Clock, instant};
use ornis_durable::{Disk, DiskError, FileName, KeptLogs, Level, Lock, LogLine, Sync};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// How long the lines that wait may take to reach the disk once the module has ended.
const LAST_WRITES: Duration = Duration::from_secs(5);

/// The folder of the logs of one module. Its files are for the account of the module, which writes
/// them, and for `ornis`, which reads them: on Linux through the group that the folder gives to
/// each new file.
#[derive(Clone, Debug)]
pub struct LogFolder {
    folder: PathBuf,
}

impl LogFolder {
    /// The logs in `folder`, which already exists.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    fn open(&self, name: &FileName) -> std::io::Result<File> {
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options
                .mode(0o640)
                .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits().cast_signed());
        }
        options.open(self.folder.join(name.as_str()))
    }
}

impl Disk for LogFolder {
    fn reader(&self, _: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        Err(DiskError::Refused)
    }

    fn write(&self, _: &FileName, _: &[u8]) -> Result<(), DiskError> {
        Err(DiskError::Refused)
    }

    fn append(&self, name: &FileName, bytes: &[u8], _: Sync) -> Result<(), DiskError> {
        let mut file = self.open(name)?;
        let before = file.metadata()?.len();
        let written = file.write_all(bytes);
        if written.is_err() {
            // On a full disk a part of the last line may be there: no line follows half a line.
            let _cut = file.set_len(before);
        }
        Ok(written?)
    }

    fn truncate(&self, _: &FileName, _: u64) -> Result<(), DiskError> {
        Err(DiskError::Refused)
    }

    fn rename(&self, _: &FileName, _: &FileName) -> Result<(), DiskError> {
        Err(DiskError::Refused)
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        match std::fs::remove_file(self.folder.join(name.as_str())) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&self.folder)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            let name = entry.file_name().to_str().and_then(FileName::new);
            files.extend(name.filter(|_| metadata.is_file()).map(|name| (name, metadata.len())));
        }
        files.sort();
        Ok(files)
    }

    fn is_empty(&self) -> Result<bool, DiskError> {
        Ok(self.files()?.is_empty())
    }

    fn keep_private(&self, _: &[FileName]) -> Result<(), DiskError> {
        Err(DiskError::Refused)
    }

    fn lock(&self, _: &FileName) -> Result<Option<Lock>, DiskError> {
        Err(DiskError::Refused)
    }
}

/// The log of one run of a service.
pub struct ServiceLog {
    queue: Arc<LineQueue>,
    written: Receiver<()>,
}

impl ServiceLog {
    /// Keep the lines of `service` in `disk`, of at most `limit` bytes in all, on a thread of its
    /// own.
    pub fn start(disk: Box<dyn Disk>, clock: Box<dyn Clock + Send>, service: &str, limit: u64) -> Self {
        let queue = Arc::new(LineQueue::default());
        let (done, written) = channel();
        let (lines, service) = (queue.clone(), service.to_owned());
        std::thread::spawn(move || {
            keep(disk.as_ref(), clock.as_ref(), &lines, &service, limit);
            let _nobody_waits = done.send(());
        });
        Self { queue, written }
    }

    /// Keep every line of `output`, until it ends, on a thread of its own.
    pub fn follow(&self, mut output: impl Read + Send + 'static) -> std::thread::JoinHandle<()> {
        let queue = self.queue.clone();
        std::thread::spawn(move || each_line(&mut output, &mut |line| queue.put(line)))
    }

    /// Say that the service is held and did not start.
    pub fn say_held(&self, clock: &dyn Clock, service: &str) {
        self.queue.put(held_line(clock, service));
    }

    /// The module has ended: write what waits, for a few seconds at most.
    pub fn end(self) {
        self.queue.end();
        let _written_or_late = self.written.recv_timeout(LAST_WRITES);
    }
}

/// The line that says that `service` is held (PRC-7.3).
pub fn held_line(clock: &dyn Clock, service: &str) -> Vec<u8> {
    let values = [("service", service.to_owned())];
    own_line(clock, Level::Info, LogKey::SERVICE_HELD, &values)
}

fn own_line(clock: &dyn Clock, level: Level, key: LogKey, values: &[(&'static str, String)]) -> Vec<u8> {
    let line = LogLine {
        timestamp: instant::written(clock.now()),
        level,
        message: log_message(key, values),
        task: None,
    };
    line.written().into_bytes()
}

/// Write each batch of `queue`. What the disk refuses is lost and counted, and the count is told
/// with the first lines that it takes again.
fn keep(disk: &dyn Disk, clock: &dyn Clock, queue: &LineQueue, service: &str, limit: u64) {
    let mut kept = None;
    while let Some(Batch { lost, bytes, lines }) = queue.next() {
        if kept.is_none() {
            kept = KeptLogs::open(disk, service, limit).ok();
        }
        let mut whole = Vec::new();
        if lost > 0 {
            let values = [("count", lost.to_string()), ("service", service.to_owned())];
            whole = own_line(clock, Level::Warn, LogKey::LINES_LOST, &values);
        }
        whole.extend(bytes);
        let written = kept.as_mut().is_some_and(|kept| kept.keep(&whole).is_ok());
        if !written {
            if lines == 0 {
                // Only the count was left, and the disk does not take it either.
                return;
            }
            queue.lose(lost + lines);
        }
    }
}

//! The log lines of `ornis` (ARC-4.1): JSON Lines as DLV-7.4 asks, each with the identifier of
//! the task or the request that caused it.

use serde::Serialize;
use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

/// How important a line is (DLV-7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Something failed.
    Error,
    /// Something may fail later.
    Warn,
    /// Something happened.
    Info,
    /// Detail for whoever looks for a cause.
    Debug,
    /// Every step.
    Trace,
}

/// One line. It never holds a secret, a token, a link or a business value (ENG-1.15).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LogLine {
    /// When, in RFC 3339, UTC.
    pub timestamp: String,
    /// How important it is.
    pub level: Level,
    /// What happened.
    pub message: String,
    /// The identifier of the task or the request, when one caused the line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

impl LogLine {
    /// The line as it is written: one JSON object and a line end.
    pub fn written(&self) -> String {
        // A structure of texts always has a JSON form.
        let mut line = serde_json::to_string(self).unwrap_or_default();
        line.push('\n');
        line
    }
}

/// Where the lines of `ornis` go. A line that cannot be written is lost: a log never stops a task.
pub trait Log: Send + Sync {
    /// Write one line.
    fn write(&self, line: &LogLine);
}

/// The lines written to a stream, such as standard output.
pub struct StreamLog<W: Write + Send> {
    stream: Mutex<W>,
}

impl<W: Write + Send> StreamLog<W> {
    /// A log on `stream`.
    pub const fn new(stream: W) -> Self {
        Self {
            stream: Mutex::new(stream),
        }
    }
}

impl<W: Write + Send> Log for StreamLog<W> {
    fn write(&self, line: &LogLine) {
        let mut stream = self.stream.lock().unwrap_or_else(PoisonError::into_inner);
        let _written = stream
            .write_all(line.written().as_bytes())
            .and_then(|()| stream.flush());
    }
}

/// The lines kept in memory, for tests. Its copies share the same lines.
#[derive(Clone, Debug, Default)]
pub struct MemoryLog {
    lines: Arc<Mutex<Vec<LogLine>>>,
}

impl MemoryLog {
    /// Every line so far.
    pub fn lines(&self) -> Vec<LogLine> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Log for MemoryLog {
    fn write(&self, line: &LogLine) {
        self.lines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line.clone());
    }
}

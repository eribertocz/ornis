//! What `ornis` writes: log lines on standard output, always in English, and the text of an error
//! on standard error when a person is there to read it (PRC-7.5).

use ornis_catalog::{Catalog, Catalogs, ErrorMessage, Language, LogKey, log_message};
use ornis_clock::{Clock, instant};
use ornis_durable::{Level, Log, LogLine};
use std::io::Write;
use std::sync::Arc;

/// Where the lines and the texts go.
pub struct Output<'streams> {
    /// The catalogs of every language.
    pub catalogs: Catalogs,
    /// The language of the person.
    pub language: Language,
    /// The log, on standard output.
    pub log: Arc<dyn Log>,
    /// The clock of the lines.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// Standard error, when it is a terminal.
    pub terminal: Option<&'streams mut dyn Write>,
}

impl Output<'_> {
    /// Write a log line that belongs to no task.
    pub fn log(&self, level: Level, key: LogKey) {
        self.line(level, log_message(key, &[]));
    }

    /// Tell `error`: its English text as one log line, and its text in the language of the person
    /// on the terminal, each with its code.
    pub fn error(&mut self, error: &ErrorMessage) {
        self.error_with(|_| error.clone());
    }

    /// The same for an error that `error` makes with a text of the catalog of each language inside.
    pub fn error_with(&mut self, error: impl Fn(&Catalog) -> ErrorMessage) {
        if let Some(english) = self.catalogs.of(Language::ENGLISH) {
            self.line(Level::Error, english.render_error(&error(english)).line());
        }
        if let (Some(terminal), Some(catalog)) = (&mut self.terminal, self.catalogs.of(self.language)) {
            // A text that cannot be written cannot be told either: the exit code still says it.
            let _written = writeln!(terminal, "{}", catalog.render_error(&error(catalog)).line());
        }
    }

    fn line(&self, level: Level, message: String) {
        self.log.write(&LogLine {
            timestamp: instant::written(self.clock.now()),
            level,
            message,
            task: None,
        });
    }
}

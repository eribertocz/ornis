//! What is wrong with a configuration (CFG-1.1).

use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_findings::Code;
use std::fmt;

/// One key that stops the start: the line where it is, and what to write there (CFG-1.5). The value is never part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The table of CFG-2 has no such key.
    KeyUnknown {
        /// The key.
        key: String,
        /// Its line, from 1.
        line: usize,
        /// The keys that may be there.
        keys: String,
    },
    /// The value of the key has not its form.
    ValueInvalid {
        /// The key.
        key: &'static str,
        /// Its line, from 1.
        line: usize,
        /// The forms that its value may have.
        forms: String,
    },
}

impl Problem {
    /// The key, such as `schedule.quiet_hour`.
    pub fn key(&self) -> &str {
        match self {
            Self::KeyUnknown { key, .. } => key,
            Self::ValueInvalid { key, .. } => key,
        }
    }

    /// What a person reads of the problem, before the name of the file.
    fn message(&self) -> ErrorMessage {
        let (error, line, (name, written)) = match self {
            Self::KeyUnknown { line, keys, .. } => (ErrorKey::CONFIGURATION_KEY_UNKNOWN, line, ("keys", keys)),
            Self::ValueInvalid { line, forms, .. } => (ErrorKey::CONFIGURATION_VALUE_INVALID, line, ("forms", forms)),
        };
        ErrorMessage::new(error, Some(ConfigurationError::CODE.as_str()))
            .with("line", line.to_string())
            .with("key", self.key())
            .with(name, written)
    }
}

/// Why a configuration cannot be used: always `ORN_CFG_INVALID`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigurationError {
    /// The file does not exist or cannot be read.
    Unreadable,
    /// The file is not TOML 1.1; its first wrong line, from 1.
    Format {
        /// The line.
        line: usize,
    },
    /// Every key that is wrong, in byte order.
    Keys(Vec<Problem>),
}

impl ConfigurationError {
    /// The code of the registry.
    pub const CODE: Code = Code::ConfigurationInvalid;

    /// What a person reads: one error for each wrong key of the file named `file`.
    pub fn messages(&self, file: &str) -> Vec<ErrorMessage> {
        let error = |key| ErrorMessage::new(key, Some(Self::CODE.as_str())).with("file", file);
        match self {
            Self::Unreadable => vec![error(ErrorKey::CONFIGURATION_UNREADABLE)],
            Self::Format { line } => vec![error(ErrorKey::CONFIGURATION_FORMAT).with("line", line.to_string())],
            Self::Keys(problems) => {
                let messages = problems.iter().map(Problem::message);
                messages.map(|message| message.with("file", file)).collect()
            }
        }
    }
}

impl fmt::Display for ConfigurationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", Self::CODE.as_str())
    }
}

impl std::error::Error for ConfigurationError {}

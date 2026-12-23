//! What is wrong with a configuration (CFG-1.1).

use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_findings::Code;
use std::fmt;

/// One key that stops the start. The value is never part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The table of CFG-2 has no such key.
    UnknownKey(String),
    /// The value of the key has not its form.
    InvalidValue(String),
}

impl Problem {
    /// The key, such as `schedule.quiet_hour`.
    pub fn key(&self) -> &str {
        match self {
            Self::UnknownKey(key) | Self::InvalidValue(key) => key,
        }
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
            Self::Keys(problems) => problems
                .iter()
                .map(|problem| match problem {
                    Problem::UnknownKey(key) => error(ErrorKey::CONFIGURATION_UNKNOWN_KEY).with("key", key),
                    Problem::InvalidValue(key) => error(ErrorKey::CONFIGURATION_INVALID_VALUE).with("key", key),
                })
                .collect(),
        }
    }
}

impl fmt::Display for ConfigurationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", Self::CODE.as_str())
    }
}

impl std::error::Error for ConfigurationError {}

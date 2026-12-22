//! The texts the program prints (PRT-6, ENG-1.9): keys of a catalog in Spanish and English, never
//! literals in code.

use crate::placeholders::fill;
use std::collections::BTreeMap;
use std::fmt;

/// The catalog in English.
const ENGLISH: &str = include_str!("../catalog/en.toml");
/// The catalog in Spanish.
const SPANISH: &str = include_str!("../catalog/es.toml");

/// A language of the catalog (PRT-2.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// English, the language when the system's is not Spanish.
    English,
    /// Spanish, addressing the person as *usted* (EXP-4.3).
    Spanish,
}

/// A key of the catalog (PRT-6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// `practical-test.usage`.
    Usage,
    /// `practical-test.administrator`.
    Administrator,
    /// `practical-test.unsupported`.
    Unsupported,
    /// `practical-test.step.candidate`.
    StepCandidate,
    /// `practical-test.step.authority`.
    StepAuthority,
    /// `practical-test.step.names`.
    StepNames,
    /// `practical-test.step.service`.
    StepService,
    /// `practical-test.step.client`.
    StepClient,
    /// `practical-test.port-taken`.
    PortTaken,
    /// `practical-test.name-silent`.
    NameSilent,
    /// `practical-test.name-taken`.
    NameTaken,
    /// `practical-test.ready`.
    Ready,
    /// `practical-test.network`.
    Network,
    /// `practical-test.first-administrator`.
    FirstAdministrator,
    /// `practical-test.failed`.
    Failed,
    /// `practical-test.mismatch`.
    Mismatch,
    /// `practical-test.no-file`.
    NoFile,
    /// `practical-test.stopped`.
    Stopped,
}

impl Key {
    /// Every key, in the order of the table of PRT-6.
    pub const ALL: [Self; 18] = [
        Self::Usage,
        Self::Administrator,
        Self::Unsupported,
        Self::StepCandidate,
        Self::StepAuthority,
        Self::StepNames,
        Self::StepService,
        Self::StepClient,
        Self::PortTaken,
        Self::NameSilent,
        Self::NameTaken,
        Self::Ready,
        Self::Network,
        Self::FirstAdministrator,
        Self::Failed,
        Self::Mismatch,
        Self::NoFile,
        Self::Stopped,
    ];

    /// The identifier of the key in the catalog, such as `practical-test.usage`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Usage => "practical-test.usage",
            Self::Administrator => "practical-test.administrator",
            Self::Unsupported => "practical-test.unsupported",
            Self::StepCandidate => "practical-test.step.candidate",
            Self::StepAuthority => "practical-test.step.authority",
            Self::StepNames => "practical-test.step.names",
            Self::StepService => "practical-test.step.service",
            Self::StepClient => "practical-test.step.client",
            Self::PortTaken => "practical-test.port-taken",
            Self::NameSilent => "practical-test.name-silent",
            Self::NameTaken => "practical-test.name-taken",
            Self::Ready => "practical-test.ready",
            Self::Network => "practical-test.network",
            Self::FirstAdministrator => "practical-test.first-administrator",
            Self::Failed => "practical-test.failed",
            Self::Mismatch => "practical-test.mismatch",
            Self::NoFile => "practical-test.no-file",
            Self::Stopped => "practical-test.stopped",
        }
    }
}

/// A text to print: a key and the values of its placeholders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    key: Key,
    values: Vec<(&'static str, String)>,
}

impl Message {
    /// The text of `key`, with no placeholder.
    pub const fn new(key: Key) -> Self {
        Self {
            key,
            values: Vec::new(),
        }
    }

    /// The same text with the placeholder `{name}` filled with `value`.
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.values.push((name, value.into()));
        self
    }

    /// The key of the text.
    pub const fn key(&self) -> Key {
        self.key
    }
}

/// Why a catalog cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// The catalog is not a TOML table of texts.
    Format,
    /// A key of PRT-6 has no text.
    Missing(&'static str),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format => formatter.write_str("catalog format"),
            Self::Missing(key) => write!(formatter, "catalog key {key} missing"),
        }
    }
}

impl std::error::Error for CatalogError {}

/// The texts of one language.
#[derive(Clone, Debug)]
pub struct Catalog {
    texts: BTreeMap<String, String>,
}

impl Catalog {
    /// The catalog of `language`.
    pub fn of(language: Language) -> Result<Self, CatalogError> {
        Self::parse(match language {
            Language::English => ENGLISH,
            Language::Spanish => SPANISH,
        })
    }

    /// The catalog written in `text`, which must give a text for every key.
    pub fn parse(text: &str) -> Result<Self, CatalogError> {
        let texts: BTreeMap<String, String> = toml::from_str(text).map_err(|_| CatalogError::Format)?;
        if let Some(key) = Key::ALL.iter().find(|key| !texts.contains_key(key.id())) {
            return Err(CatalogError::Missing(key.id()));
        }
        Ok(Self { texts })
    }

    /// The keys of the catalog, in byte order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.texts.keys().map(String::as_str)
    }

    /// The text of `key` with its placeholders, as the catalog writes it.
    pub fn template(&self, key: Key) -> &str {
        self.texts.get(key.id()).map_or("", String::as_str)
    }

    /// The text of `message`, every placeholder filled.
    pub fn render(&self, message: &Message) -> String {
        fill(self.template(message.key), |name| {
            let found = message.values.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| value.clone())
        })
    }
}

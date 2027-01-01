//! The texts of each language.

use crate::key::{ErrorKey, Key, LogKey};
use crate::language::{FILES, Language};
use crate::message::{ErrorMessage, ErrorText, Message, fill};
use std::collections::BTreeMap;
use std::fmt;

/// The messages of the log lines.
const LOG: &str = include_str!("../catalog/log.toml");

/// Why a catalog cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// The catalog is not a TOML table of texts.
    Format,
    /// A key has no text.
    Missing(String),
    /// A text has no key.
    Unknown(String),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format => formatter.write_str("the catalog is not a table of texts"),
            Self::Missing(key) => write!(formatter, "the catalog has no text for {key}"),
            Self::Unknown(key) => write!(formatter, "the catalog has a text for no key: {key}"),
        }
    }
}

impl std::error::Error for CatalogError {}

type Texts = BTreeMap<String, String>;

/// The texts of one language.
#[derive(Clone, Debug)]
pub struct Catalog {
    texts: Texts,
}

/// The identifiers of the two texts of an error.
fn error_identifiers(key: ErrorKey) -> [String; 2] {
    ["happened", "next"].map(|part| format!("{}.{part}", key.identifier()))
}

impl Catalog {
    /// The catalog written in `text`: one text for every key, and none for any other.
    pub fn parse(text: &str) -> Result<Self, CatalogError> {
        let texts: Texts = toml::from_str(text).map_err(|_| CatalogError::Format)?;
        let plain = Key::ALL.iter().map(|key| key.identifier().to_owned());
        let errors = ErrorKey::ALL.iter().flat_map(|key| error_identifiers(*key));
        let expected: Vec<String> = plain.chain(errors).collect();
        if let Some(missing) = expected.iter().find(|key| !texts.contains_key(*key)) {
            return Err(CatalogError::Missing(missing.clone()));
        }
        if let Some(unknown) = texts.keys().find(|key| !expected.contains(key)) {
            return Err(CatalogError::Unknown(unknown.clone()));
        }
        Ok(Self { texts })
    }

    /// Every text with its key, in byte order of the keys, its placeholders not filled.
    pub fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.texts.iter().map(|(key, text)| (key.as_str(), text.as_str()))
    }

    /// The text of `message`, every placeholder filled.
    pub fn render(&self, message: &Message) -> String {
        fill(self.text(message.key.identifier()), &self.values(message))
    }

    /// Every placeholder of `message` with its value, for who fills the text somewhere else.
    pub fn values(&self, message: &Message) -> Vec<(&'static str, String)> {
        let texts = message.texts.iter().map(|(name, text)| (*name, self.render(text)));
        message.values.iter().cloned().chain(texts).collect()
    }

    /// The two texts of `error`, every placeholder filled, and its code.
    pub fn render_error(&self, error: &ErrorMessage) -> ErrorText {
        let [happened, next] = error_identifiers(error.key).map(|key| fill(self.text(&key), &error.values));
        ErrorText {
            happened,
            next,
            code: error.code,
        }
    }

    /// The text of a key; [`Catalog::parse`] refuses a catalog without it.
    fn text(&self, identifier: &str) -> &str {
        self.texts.get(identifier).map_or("", String::as_str)
    }
}

/// The catalogs of every language, built into the program.
#[derive(Clone, Debug)]
pub struct Catalogs {
    catalogs: BTreeMap<Language, Catalog>,
}

impl Catalogs {
    /// Read the catalogs of the program.
    pub fn read() -> Result<Self, CatalogError> {
        let catalogs = Language::all()
            .zip(FILES)
            .map(|(language, (_, text))| Ok((language, Catalog::parse(text)?)))
            .collect::<Result<_, CatalogError>>()?;
        Ok(Self { catalogs })
    }

    /// The catalog of `language`, which always exists: a language is one of the catalogs.
    pub fn of(&self, language: Language) -> Option<&Catalog> {
        self.catalogs.get(&language)
    }
}

/// The message of a log line, its placeholders filled with `values`.
pub fn log_message(key: LogKey, values: &[(&'static str, String)]) -> String {
    let texts: Texts = toml::from_str(LOG).unwrap_or_default();
    texts
        .get(key.identifier())
        .map_or_else(|| key.identifier().to_owned(), |text| fill(text, values))
}

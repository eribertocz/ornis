//! A text with the values of its placeholders.

use crate::key::{ErrorKey, Key};

/// The values of the placeholders of a text. None is ever a secret, a one-time link or a business
/// value (NTC-1.6, ENG-1.15).
pub(crate) type Values = Vec<(&'static str, String)>;

/// A text to show: a key and the values of its placeholders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub(crate) key: Key,
    pub(crate) values: Values,
    /// The placeholders whose value is another text, in the same language.
    pub(crate) texts: Vec<(&'static str, Self)>,
}

impl Message {
    /// The text of `key`, with no placeholder.
    pub const fn new(key: Key) -> Self {
        Self {
            key,
            values: Vec::new(),
            texts: Vec::new(),
        }
    }

    /// The same text with the placeholder `{name}` filled with `value`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.values.push((name, value.into()));
        self
    }

    /// The same text with the placeholder `{name}` filled with the text of `message`.
    #[must_use]
    pub fn with_text(mut self, name: &'static str, message: Self) -> Self {
        self.texts.push((name, message));
        self
    }
}

/// An error to show: a key, the values of its placeholders and the code shown beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorMessage {
    pub(crate) key: ErrorKey,
    pub(crate) code: Option<&'static str>,
    pub(crate) values: Values,
}

impl ErrorMessage {
    /// The error `key`, shown with `code` when it has one.
    pub const fn new(key: ErrorKey, code: Option<&'static str>) -> Self {
        Self {
            key,
            code,
            values: Vec::new(),
        }
    }

    /// The same error with the placeholder `{name}` filled with `value`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.values.push((name, value.into()));
        self
    }

    /// The key of the error.
    pub const fn key(&self) -> ErrorKey {
        self.key
    }

    /// The value of the placeholder `{name}`, when it was given.
    pub fn value(&self, name: &str) -> Option<&str> {
        let known = self.values.iter().find(|(known, _)| *known == name);
        known.map(|(_, value)| value.as_str())
    }

    /// Every placeholder with its value, for who fills the text somewhere else.
    pub fn values(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.values.iter().map(|(name, value)| (*name, value.as_str()))
    }

    /// The code of the registry shown beside the text.
    pub const fn code(&self) -> Option<&'static str> {
        self.code
    }
}

/// An error as a person reads it (EXP-4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorText {
    /// What happened.
    pub happened: String,
    /// What to do next.
    pub next: String,
    /// The code shown beside the text.
    pub code: Option<&'static str>,
}

impl ErrorText {
    /// The error on one line, its code at the end between brackets.
    pub fn line(&self) -> String {
        let text = format!("{} {}", self.happened, self.next);
        self.code
            .map_or_else(|| text.clone(), |code| format!("{text} [{code}]"))
    }
}

/// `text` with every placeholder `{name}` of `values` filled; any other brace is kept. A value is
/// never read for placeholders itself.
pub(crate) fn fill(text: &str, values: &[(&'static str, String)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        filled.push_str(before);
        let found = after.split_once('}').and_then(|(name, following)| {
            let (_, value) = values.iter().find(|(known, _)| *known == name)?;
            Some((value, following))
        });
        if let Some((value, following)) = found {
            filled.push_str(value);
            rest = following;
        } else {
            filled.push('{');
            rest = after;
        }
    }
    filled.push_str(rest);
    filled
}

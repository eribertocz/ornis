//! The languages of the catalog.

use std::fmt;

/// The files of the catalog, one per language, in byte order of their codes.
pub(crate) const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// A language of the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Language(&'static str);

impl Language {
    /// English, the language when the catalog does not have that of the system.
    pub const ENGLISH: Self = Self("en");

    /// Every language of the catalog, in byte order of the codes.
    pub fn all() -> impl Iterator<Item = Self> {
        FILES.iter().map(|(code, _)| Self(code))
    }

    /// The language of a code such as `es`, or `None` when the catalog does not have it.
    pub fn of_code(code: &str) -> Option<Self> {
        Self::all().find(|language| language.0 == code)
    }

    /// The language of a locale such as `es_ES.UTF-8` or `es-CO`; English when the catalog does
    /// not have it.
    pub fn of_locale(locale: &str) -> Self {
        let code = locale.split(['_', '.', '@', '-']).next().unwrap_or_default();
        Self::of_code(&code.to_ascii_lowercase()).unwrap_or(Self::ENGLISH)
    }

    /// The code, two letters.
    pub const fn code(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for Language {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

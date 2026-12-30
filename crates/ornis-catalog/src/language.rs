//! The languages of the catalog.

use std::fmt;

/// The files of the catalog, one per language, in byte order of their codes.
pub(crate) const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The variables of the locale, in the order the first set one decides.
const LOCALE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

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

    /// The language given by the first set, non-empty variable of the locale, read through
    /// `variable`; English when none is set.
    pub fn of_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        LOCALE_VARIABLES
            .iter()
            .find_map(|name| variable(name).filter(|value| !value.is_empty()))
            .map_or(Self::ENGLISH, |locale| Self::of_locale(&locale))
    }

    /// The language of a Windows language identifier, by its primary language: `0x0A` is Spanish.
    pub fn of_windows_identifier(identifier: u16) -> Self {
        Self::of_locale(if identifier & 0x03FF == 0x000A { "es" } else { "en" })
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

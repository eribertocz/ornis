//! The languages of the catalog.

use std::fmt;

/// The files of the catalog, one per language, in byte order of their codes.
pub(crate) const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The variables of the locale, in the order the first set one decides.
const LOCALE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// The most languages of a browser that are looked at.
const MOST_ASKED: usize = 32;

/// The language of `part`, such as `es-CO;q=0.8`, with its weight in thousandths; `None` for one that the catalog does not have or
/// that the browser refuses.
fn asked_of(part: &str) -> Option<(u32, Language)> {
    let mut pieces = part.split(';').map(str::trim);
    let code = pieces.next()?.split('-').next()?.to_ascii_lowercase();
    let weight = pieces.find_map(|piece| piece.strip_prefix("q="));
    let weight = weight.map_or(1000, |text| {
        let (whole, rest) = text.split_once('.').unwrap_or((text, ""));
        let digits = rest.chars().chain("000".chars()).take(3);
        let thousandths = digits.collect::<String>().parse::<u32>().unwrap_or(0);
        if whole == "1" { 1000 } else { thousandths }
    });
    let language = Language::of_code(&code)?;
    (weight > 0).then_some((weight, language))
}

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

    /// The language that a browser asks for in `accept`, its header `Accept-Language`: the first of the catalog in its order of
    /// preference, English when there is none.
    pub fn of_browser(accept: &str) -> Self {
        let mut asked: Vec<(u32, Self)> = accept.split(',').take(MOST_ASKED).filter_map(asked_of).collect();
        // Those of one weight keep their order.
        asked.sort_by_key(|(weight, _)| std::cmp::Reverse(*weight));
        asked.first().map_or(Self::ENGLISH, |(_, language)| *language)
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

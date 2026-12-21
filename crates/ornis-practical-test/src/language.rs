//! The language of the texts (PRT-2.9): Spanish when the language of the system is Spanish,
//! English otherwise.

use crate::catalog::Language;

/// The variables of the locale, in the order the first set one decides (PRT-2.9).
pub const LOCALE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// The language of a locale such as `es_ES.UTF-8`: Spanish when its language is `es`.
pub fn language_of_locale(locale: &str) -> Language {
    let language = locale.split(['_', '.', '@', '-']).next().unwrap_or("");
    if language.eq_ignore_ascii_case("es") {
        Language::Spanish
    } else {
        Language::English
    }
}

/// The language given by the first set, non-empty one of [`LOCALE_VARIABLES`], read through
/// `variable`; English when none is set.
pub fn language_of_environment(variable: impl Fn(&str) -> Option<String>) -> Language {
    LOCALE_VARIABLES
        .iter()
        .find_map(|name| variable(name).filter(|value| !value.is_empty()))
        .map_or(Language::English, |locale| language_of_locale(&locale))
}

/// The language of a Windows language identifier: Spanish when its primary language is
/// `LANG_SPANISH` (`0x0A`).
pub const fn language_of_windows_identifier(identifier: u16) -> Language {
    if identifier & 0x03FF == 0x000A {
        Language::Spanish
    } else {
        Language::English
    }
}

/// The language of this system (PRT-2.9): on Windows its user interface language, elsewhere the
/// locale of the environment.
pub fn system_language() -> Language {
    #[cfg(windows)]
    {
        language_of_windows_identifier(ornis_windows::user_interface_language())
    }
    #[cfg(not(windows))]
    {
        language_of_environment(|name| std::env::var(name).ok())
    }
}

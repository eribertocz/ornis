//! The language of the person: that of the configuration, or of the system (EXP-4.3).

use ornis_catalog::Language;

/// The variables of the locale, in the order the first set one decides.
const LOCALE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// The language given by the first set, non-empty variable of the locale, read through
/// `variable`; English when none is set.
pub fn of_environment(variable: impl Fn(&str) -> Option<String>) -> Language {
    LOCALE_VARIABLES
        .iter()
        .find_map(|name| variable(name).filter(|value| !value.is_empty()))
        .map_or(Language::ENGLISH, |locale| Language::of_locale(&locale))
}

/// The language of a Windows language identifier, by its primary language: `0x0A` is Spanish.
pub fn of_windows_identifier(identifier: u16) -> Language {
    Language::of_locale(if identifier & 0x03FF == 0x000A { "es" } else { "en" })
}

/// The language of this system.
pub fn of_system() -> Language {
    #[cfg(windows)]
    {
        of_windows_identifier(ornis_windows::user_interface_language())
    }
    #[cfg(not(windows))]
    {
        of_environment(|name| std::env::var(name).ok())
    }
}

//! The language of the person: that of the configuration, or of the system (EXP-4.3).

use ornis_catalog::Language;

/// The language of this system.
pub fn of_system() -> Language {
    #[cfg(windows)]
    {
        Language::of_windows_identifier(ornis_windows::user_interface_language())
    }
    #[cfg(not(windows))]
    {
        Language::of_environment(|name| std::env::var(name).ok())
    }
}

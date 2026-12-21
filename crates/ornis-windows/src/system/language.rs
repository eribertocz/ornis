//! The user interface language of the system (PRT-2.9).

use windows_sys::Win32::Globalization::GetSystemDefaultUILanguage;

/// The language identifier of the user interface of the system, such as `0x0C0A` for Spanish.
pub fn user_interface_language() -> u16 {
    // SAFETY: the call takes no argument and only returns a value.
    unsafe { GetSystemDefaultUILanguage() }
}

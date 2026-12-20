//! Whether the process runs as an elevated administrator (PRT-2.6).

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Whether the token of this process is elevated.
pub fn is_elevated_administrator() -> bool {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of the current process needs no closing; `token` receives a
    // handle that is closed below.
    let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if opened == 0 {
        return false;
    }
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut length = 0u32;
    let size = u32::try_from(size_of::<TOKEN_ELEVATION>()).unwrap_or(0);
    // SAFETY: `elevation` is a buffer of `size` bytes for the class `TokenElevation`, and the
    // token was opened with `TOKEN_QUERY`.
    let read = unsafe { GetTokenInformation(token, TokenElevation, (&raw mut elevation).cast(), size, &mut length) };
    // SAFETY: `token` is a handle this function opened and uses no more.
    unsafe { CloseHandle(token) };
    read != 0 && elevation.TokenIsElevated != 0
}

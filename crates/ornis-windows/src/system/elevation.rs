//! Whether the process, or the caller of a pipe, runs as an elevated administrator (PRT-2.6, PRC-5.2).

use super::permissions::well_known;
use std::io;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    CheckTokenMembership, GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    WinBuiltinAdministratorsSid,
};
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
    let elevated = is_elevated(token);
    // SAFETY: `token` is a handle this function opened and uses no more.
    unsafe { CloseHandle(token) };
    elevated.unwrap_or(false)
}

/// Whether `token`, one with which a thread acts for another account, is elevated and of the administrators: a
/// member of them that is not elevated has that group only to be refused by it, and does not count.
pub fn is_of_an_elevated_administrator(token: HANDLE) -> io::Result<bool> {
    let mut administrators = well_known(WinBuiltinAdministratorsSid)?;
    let mut is_member = 0;
    // SAFETY: `token` is open to be queried, and `administrators` holds a valid identifier during the call.
    if unsafe { CheckTokenMembership(token, administrators.as_mut_ptr().cast(), &mut is_member) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(is_member != 0 && is_elevated(token)?)
}

/// Whether the system says that `token`, opened to be queried, is elevated.
fn is_elevated(token: HANDLE) -> io::Result<bool> {
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut length = 0u32;
    let size = u32::try_from(size_of::<TOKEN_ELEVATION>()).unwrap_or(0);
    // SAFETY: `elevation` is a buffer of `size` bytes for the class `TokenElevation`, and the
    // token was opened with `TOKEN_QUERY`.
    let read = unsafe { GetTokenInformation(token, TokenElevation, (&raw mut elevation).cast(), size, &mut length) };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(elevation.TokenIsElevated != 0)
}

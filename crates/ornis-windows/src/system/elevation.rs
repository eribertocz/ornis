//! Whether the process, or the caller of a pipe, runs as an elevated administrator (PRT-2.6, PRC-5.2), and how a program asks
//! the system for it (BKP-2.11).

use super::permissions::well_known;
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    CheckTokenMembership, GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    WinBuiltinAdministratorsSid,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

/// A window as its program wants it (`SW_SHOWNORMAL`).
const NORMAL_WINDOW: i32 = 1;

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// Run `program` with `arguments`, which need no quotes, as an administrator, in a window of its own, and give its exit code.
/// The system asks the person in its own dialog; without the permission it is an error, and nothing ran.
pub fn run_as_administrator(program: &Path, arguments: &str) -> io::Result<u32> {
    let (verb, file) = (wide(OsStr::new("runas")), wide(program.as_os_str()));
    let arguments = wide(OsStr::new(arguments));
    let size = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).map_err(io::Error::other)?;
    let mut asked = SHELLEXECUTEINFOW {
        cbSize: size,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: arguments.as_ptr(),
        nShow: NORMAL_WINDOW,
        ..Default::default()
    };
    // SAFETY: `asked` says its size, and each text ends with a zero and is alive until the end of this function.
    if unsafe { ShellExecuteExW(&raw mut asked) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if asked.hProcess.is_null() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let mut code = 0;
    // SAFETY: `hProcess` is a handle that the call gave to this function, which closes it below and uses it no more.
    let ended = unsafe {
        WaitForSingleObject(asked.hProcess, INFINITE);
        let ended = GetExitCodeProcess(asked.hProcess, &raw mut code);
        CloseHandle(asked.hProcess);
        ended
    };
    if ended == 0 {
        Err(io::ErrorKind::Other.into())
    } else {
        Ok(code)
    }
}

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

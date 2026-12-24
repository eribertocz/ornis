//! The accounts of Windows as security identifiers (PRC-5.4, ARC-1.3): of a name, of this process
//! and of a token.

use std::io;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{
    GetTokenInformation, LookupAccountNameW, PSID, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// `text` as a zero-terminated text.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The security identifier `sid` as text, such as `S-1-5-18`.
///
/// # Safety
///
/// `sid` points to a valid security identifier that lives until the call returns.
// SAFETY: the caller keeps what "Safety" above states; every call says why it does.
pub unsafe fn text_of_sid(sid: PSID) -> io::Result<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `sid` is valid, as the caller states; `text` receives a text that is freed below.
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut length = 0;
    // SAFETY: the system wrote a zero-terminated text: every unit up to its zero may be read.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: `text` has `length` units before its zero, as just counted.
    let written = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) });
    // SAFETY: `text` was allocated by `ConvertSidToStringSidW` and is used no more.
    unsafe { LocalFree(text as HLOCAL) };
    Ok(written)
}

/// The security identifier of the account `name`, such as `NT SERVICE\ornis`.
pub fn sid_of_account(name: &str) -> io::Result<String> {
    let name = wide(name);
    let (mut sid, mut domain) = (vec![0u64; 16], vec![0u16; 512]);
    let (mut sid_bytes, mut domain_units) = (128u32, 512u32);
    let mut kind: SID_NAME_USE = 0;
    // SAFETY: `name` is zero-terminated; `sid` has 128 bytes and `domain` 512 units, as the two
    // sizes say, and the system writes no more than them.
    let found = unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            name.as_ptr(),
            sid.as_mut_ptr().cast(),
            &mut sid_bytes,
            domain.as_mut_ptr(),
            &mut domain_units,
            &mut kind,
        )
    };
    if found == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the system wrote a valid identifier in `sid`.
    unsafe { text_of_sid(sid.as_mut_ptr().cast()) }
}

/// The security identifier of the account of this process.
pub fn own_sid() -> io::Result<String> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of this process needs no closing; `token` receives a handle that
    // is closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let sid = sid_of_token(token);
    // SAFETY: `token` was opened above and is used no more.
    unsafe { CloseHandle(token) };
    sid
}

/// The security identifier of the user of `token`, opened to be queried.
pub fn sid_of_token(token: HANDLE) -> io::Result<String> {
    // Eight-byte units, so that the structure is aligned; a user is never larger than this.
    let mut user = vec![0u64; 32];
    let mut length = 0u32;
    // SAFETY: `user` is a buffer of 256 bytes for the class `TokenUser`; the system writes no more.
    let read = unsafe { GetTokenInformation(token, TokenUser, user.as_mut_ptr().cast(), 256, &mut length) };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the system wrote a `TOKEN_USER` at the start of the aligned buffer, whose identifier
    // is in the same buffer, which lives until the end of this function.
    unsafe { text_of_sid((*user.as_ptr().cast::<TOKEN_USER>()).User.Sid) }
}

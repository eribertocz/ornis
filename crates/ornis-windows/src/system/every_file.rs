//! The privileges with which the system opens a file whatever its list says (PRC-5.4), enabled only while one is opened: an
//! account owns what it makes, and may deny it to everybody.

use std::io;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, ImpersonateSelf, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW,
    RevertToSelf, SE_PRIVILEGE_ENABLED, SecurityImpersonation, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    TokenPrivileges,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken};

/// To read every file, to write and delete every file, and to become the owner of one.
const PRIVILEGES: [&str; 3] = ["SeBackupPrivilege", "SeRestorePrivilege", "SeTakeOwnershipPrivilege"];

/// While it lives, this thread acts with its own copy of the rights of the process.
struct OwnRights;

impl OwnRights {
    fn new() -> io::Result<Self> {
        // SAFETY: the call takes no pointer; what it does to this thread ends when the value drops.
        if unsafe { ImpersonateSelf(SecurityImpersonation) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self)
    }
}

impl Drop for OwnRights {
    fn drop(&mut self) {
        // SAFETY: the call takes nothing.
        if unsafe { RevertToSelf() } == 0 {
            // Whatever this thread opened next would be opened with every privilege.
            std::process::abort();
        }
    }
}

/// The identifier of the privilege `name` in this computer.
fn identifier_of(name: &str) -> io::Result<LUID> {
    let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut identifier = LUID::default();
    // SAFETY: `name` is zero-terminated, and `identifier` receives one value.
    if unsafe { LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut identifier) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(identifier)
}

/// Enable `name` in `token`, or put it out of use. A process that does not have it goes on without it: what it opens then
/// says so.
fn set(token: HANDLE, name: &str, is_enabled: bool) -> io::Result<()> {
    let wanted = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: identifier_of(name)?,
            Attributes: if is_enabled { SE_PRIVILEGE_ENABLED } else { 0 },
        }],
    };
    // SAFETY: `token` is open to be adjusted; `wanted` holds the one privilege that it counts, and the state of before is
    // not asked for.
    let adjusted = unsafe { AdjustTokenPrivileges(token, 0, &wanted, 0, std::ptr::null_mut(), std::ptr::null_mut()) };
    if adjusted == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Do `open` and, when the system denies it, do it again with the privileges that this process has for every file. They
/// are of this thread alone, and end with the call.
pub fn open_any<T>(open: impl Fn() -> io::Result<T>) -> io::Result<T> {
    match open() {
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {}
        other => return other,
    }
    let _own_rights = OwnRights::new()?;
    let mut token: HANDLE = std::ptr::null_mut();
    let asked = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
    // SAFETY: the pseudo handle of this thread needs no closing; `token` receives a handle that is closed below.
    if unsafe { OpenThreadToken(GetCurrentThread(), asked, 1, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let enabled = PRIVILEGES.iter().try_for_each(|name| set(token, name, true));
    // SAFETY: `token` is a handle this function opened and uses no more.
    unsafe { CloseHandle(token) };
    enabled?;
    open()
}

/// Do `what` with the token of this process, open for `asked`.
fn with_own_token<T>(asked: u32, what: impl FnOnce(HANDLE) -> io::Result<T>) -> io::Result<T> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of the current process needs no closing; `token` receives a handle that is closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), asked, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let done = what(token);
    // SAFETY: `token` is a handle this function opened and uses no more.
    unsafe { CloseHandle(token) };
    done
}

/// Put the privileges for every file out of use in this process, whoever started it: from here on only [`open_any`] uses
/// them.
pub fn put_file_privileges_out_of_use() -> io::Result<()> {
    with_own_token(TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, |token| {
        PRIVILEGES.iter().try_for_each(|name| set(token, name, false))
    })
}

/// Which of the privileges for every file are in use in this process now, as its token says.
pub fn file_privileges_in_use() -> io::Result<Vec<&'static str>> {
    let mut answer = vec![0_u32; 1024];
    let size = u32::try_from(answer.len() * 4).map_err(|_| io::ErrorKind::InvalidInput)?;
    with_own_token(TOKEN_QUERY, |token| {
        let (room, mut length) = (answer.as_mut_ptr().cast(), 0);
        // SAFETY: `token` is open to be queried, and `answer` has the `size` bytes that the system may write, aligned to the
        // 4 bytes that its numbers need.
        let read = unsafe { GetTokenInformation(token, TokenPrivileges, room, size, &mut length) };
        if read == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })?;
    // Their number, and for each its identifier, in two numbers, and its attributes.
    let (count, rest) = answer.split_first().ok_or(io::ErrorKind::InvalidData)?;
    let count = usize::try_from(*count).map_err(|_| io::ErrorKind::InvalidData)?;
    let entries = rest.as_chunks::<3>().0.iter().take(count);
    let enabled = entries.filter(|entry| entry[2] & SE_PRIVILEGE_ENABLED != 0);
    let enabled: Vec<(u32, u32)> = enabled.map(|entry| (entry[0], entry[1])).collect();
    let mut found = Vec::new();
    for name in PRIVILEGES {
        let identifier = identifier_of(name)?;
        if enabled.contains(&(identifier.LowPart, identifier.HighPart.cast_unsigned())) {
            found.push(name);
        }
    }
    Ok(found)
}

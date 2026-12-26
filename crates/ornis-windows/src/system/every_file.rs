//! The privileges with which the system opens a file whatever its list says (PRC-5.4), enabled only while one is opened: an
//! account owns what it makes, and may deny it to everybody.

use std::io;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, ImpersonateSelf, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, RevertToSelf,
    SE_PRIVILEGE_ENABLED, SecurityImpersonation, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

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

/// Enable `name` in `token`. A process that does not have it goes on without it: what it opens then says so.
fn enable(token: HANDLE, name: &str) -> io::Result<()> {
    let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut identifier = LUID::default();
    // SAFETY: `name` is zero-terminated, and `identifier` receives one value.
    if unsafe { LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut identifier) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let wanted = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: identifier,
            Attributes: SE_PRIVILEGE_ENABLED,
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
    let enabled = PRIVILEGES.iter().try_for_each(|name| enable(token, name));
    // SAFETY: `token` is a handle this function opened and uses no more.
    unsafe { CloseHandle(token) };
    enabled?;
    open()
}

//! Explicit, non-inherited permissions of files and folders (PRC-5.4, PRT-2.8): SYSTEM and
//! Administrators, and the accounts given, nothing else.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    EXPLICIT_ACCESS_W, NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, SET_ACCESS, SetEntriesInAclW, SetNamedSecurityInfoW,
    TRUSTEE_IS_NAME, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN, TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows_sys::Win32::Security::{
    ACL, CreateWellKnownSid, DACL_SECURITY_INFORMATION, NO_INHERITANCE, PROTECTED_DACL_SECURITY_INFORMATION,
    SECURITY_MAX_SID_SIZE, SUB_CONTAINERS_AND_OBJECTS_INHERIT, WELL_KNOWN_SID_TYPE, WinBuiltinAdministratorsSid,
    WinLocalSystemSid,
};

/// Every right on a file or folder.
const GENERIC_ALL: u32 = 0x1000_0000;
/// Read, with execute for a program (`FILE_GENERIC_READ | FILE_GENERIC_EXECUTE`).
const READ: u32 = 0x0012_00A9;
/// Read, write, execute and delete (`FILE_GENERIC_READ | FILE_GENERIC_WRITE |
/// FILE_GENERIC_EXECUTE | DELETE`).
const READ_WRITE: u32 = 0x0013_01BF;

/// What an account may do with a file or a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Read, and run a program.
    Read,
    /// Read, write, run and delete.
    ReadWrite,
}

/// An entry for an account named as Windows names it, such as `NT SERVICE\name`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grant<'a> {
    /// The account.
    pub account: &'a str,
    /// What it may do.
    pub access: Access,
}

/// A well-known group as a security identifier.
pub fn well_known(kind: WELL_KNOWN_SID_TYPE) -> io::Result<Vec<u8>> {
    let mut sid = vec![0u8; SECURITY_MAX_SID_SIZE as usize];
    let mut size = SECURITY_MAX_SID_SIZE;
    // SAFETY: `sid` is a buffer of `size` bytes; no domain is given for a built-in group.
    let made = unsafe { CreateWellKnownSid(kind, std::ptr::null_mut(), sid.as_mut_ptr().cast(), &mut size) };
    if made == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(sid)
    }
}

/// An entry that sets `rights` for the trustee `name` of `form`.
fn entry(rights: u32, inheritance: u32, form: i32, kind: i32, name: *mut u16) -> EXPLICIT_ACCESS_W {
    EXPLICIT_ACCESS_W {
        grfAccessPermissions: rights,
        grfAccessMode: SET_ACCESS,
        grfInheritance: inheritance,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: std::ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: form,
            TrusteeType: kind,
            ptstrName: name,
        },
    }
}

/// Give `path` explicit entries for SYSTEM and Administrators with every right, and for each
/// grant, and no inherited entry. On a folder the entries are inherited by what it holds.
pub fn protect(path: &Path, grants: &[Grant<'_>]) -> io::Result<()> {
    let inheritance = if path.is_dir() {
        SUB_CONTAINERS_AND_OBJECTS_INHERIT
    } else {
        NO_INHERITANCE
    };
    let mut system = well_known(WinLocalSystemSid)?;
    let mut administrators = well_known(WinBuiltinAdministratorsSid)?;
    let mut names: Vec<Vec<u16>> = grants
        .iter()
        .map(|grant| grant.account.encode_utf16().chain(std::iter::once(0)).collect())
        .collect();
    let mut entries = vec![
        entry(
            GENERIC_ALL,
            inheritance,
            TRUSTEE_IS_SID,
            TRUSTEE_IS_WELL_KNOWN_GROUP,
            system.as_mut_ptr().cast(),
        ),
        entry(
            GENERIC_ALL,
            inheritance,
            TRUSTEE_IS_SID,
            TRUSTEE_IS_WELL_KNOWN_GROUP,
            administrators.as_mut_ptr().cast(),
        ),
    ];
    for (grant, name) in grants.iter().zip(names.iter_mut()) {
        let rights = match grant.access {
            Access::Read => READ,
            Access::ReadWrite => READ_WRITE,
        };
        entries.push(entry(
            rights,
            inheritance,
            TRUSTEE_IS_NAME,
            TRUSTEE_IS_UNKNOWN,
            name.as_mut_ptr(),
        ));
    }
    set_entries(path, &entries)
}

/// Replace the list of entries of `path` with `entries`, protected from inheritance.
fn set_entries(path: &Path, entries: &[EXPLICIT_ACCESS_W]) -> io::Result<()> {
    let count = u32::try_from(entries.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut list: *mut ACL = std::ptr::null_mut();
    // SAFETY: `entries` holds `count` entries whose trustees live until the call returns; the new
    // list is allocated by the system and freed below.
    let status = unsafe { SetEntriesInAclW(count, entries.as_ptr(), std::ptr::null(), &mut list) };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(i32::try_from(status).unwrap_or(i32::MAX)));
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is the zero-terminated path and `list` the list made above; only the list
    // of entries is set, protected from the entries of the parent.
    let status = unsafe {
        SetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            list,
            std::ptr::null(),
        )
    };
    // SAFETY: `list` was allocated by `SetEntriesInAclW` and is used no more.
    unsafe { LocalFree(list as HLOCAL) };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(i32::try_from(status).unwrap_or(i32::MAX)))
    }
}

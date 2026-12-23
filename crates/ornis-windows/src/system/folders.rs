//! The folders of the installation: where the system wants them, who owns one and who may do what
//! in it (PRC-5.4, PRC-5.9).

use super::accounts::{sid_of_account, text_of_sid};
use super::descriptor::Descriptor;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, FOLDERID_ProgramFiles, SHGetKnownFolderPath};
use windows_sys::core::GUID;

/// Read, list and run.
const READ: &str = "0x1200a9";
/// Read, write, make and run, but not delete: what an account may do with a folder of its own, so
/// that it cannot take the folder itself away.
const WRITE_HERE: &str = "0x1201bf";
/// The same and delete: what it may do with everything inside.
const WRITE_INSIDE: &str = "0x1301bf";

/// What an account may do in a folder or with a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowed {
    /// Read everything in it.
    Read,
    /// Read, write and delete everything in it, but not the folder itself.
    Write,
}

/// The folder `identifier` of the system.
fn known_folder(identifier: &GUID) -> io::Result<PathBuf> {
    let mut path: *mut u16 = std::ptr::null_mut();
    // SAFETY: the identifier is valid; `path` receives a text that is freed below in every case.
    let result = unsafe { SHGetKnownFolderPath(identifier, 0, std::ptr::null_mut(), &mut path) };
    let mut found = Err(io::Error::from(io::ErrorKind::NotFound));
    if result == 0 && !path.is_null() {
        let mut length = 0;
        // SAFETY: the system wrote a zero-terminated text: every unit up to its zero may be read.
        while unsafe { *path.add(length) } != 0 {
            length += 1;
        }
        // SAFETY: `path` has `length` units before its zero, as just counted.
        let units = unsafe { std::slice::from_raw_parts(path, length) };
        found = Ok(PathBuf::from(std::ffi::OsString::from_wide(units)));
    }
    // SAFETY: the text was allocated by the call above, or is null, and is used no more.
    unsafe { CoTaskMemFree(path.cast()) };
    found
}

/// The folder that the system states for programs.
pub fn programs_folder() -> io::Result<PathBuf> {
    known_folder(&FOLDERID_ProgramFiles)
}

/// The folder that the system states for the data that every account shares.
pub fn data_folder() -> io::Result<PathBuf> {
    known_folder(&FOLDERID_ProgramData)
}

/// `path` as a zero-terminated text.
fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The error of a call that returns its status.
fn succeeded(status: u32) -> io::Result<()> {
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status.cast_signed()))
    }
}

/// The security identifier of the owner of `path`; of what it leads to, when it is a link.
pub fn owner_of(path: &Path) -> io::Result<String> {
    let path = wide_path(path);
    let mut owner: PSID = std::ptr::null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: `path` is zero-terminated; `descriptor` receives an allocation that holds `owner` and
    // is freed when it drops.
    succeeded(unsafe {
        GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        )
    })?;
    let descriptor = Descriptor::of_the_system(descriptor);
    // SAFETY: `owner` points inside `descriptor`, which lives until the end of this function.
    let sid = unsafe { text_of_sid(owner) };
    drop(descriptor);
    sid
}

/// The entries of `accounts` for a folder, or for a file.
fn entries(accounts: &[(&str, Allowed)], is_folder: bool) -> io::Result<String> {
    // The system and its administrators, in everything and in what is made later.
    let inherited = if is_folder { "OICI" } else { "" };
    let mut entries = format!("(A;{inherited};FA;;;SY)(A;{inherited};FA;;;BA)");
    for (account, allowed) in accounts {
        let sid = sid_of_account(account)?;
        entries += &match (allowed, is_folder) {
            (Allowed::Read, _) => format!("(A;{inherited};{READ};;;{sid})"),
            (Allowed::Write, false) => format!("(A;;{WRITE_INSIDE};;;{sid})"),
            (Allowed::Write, true) => format!("(A;;{WRITE_HERE};;;{sid})(A;OICIIO;{WRITE_INSIDE};;;{sid})"),
        };
    }
    Ok(entries)
}

/// Make `path` of the administrators of the system, and let only the system, them and `accounts`,
/// each named as Windows names it, do what is said: nothing is inherited from the folder above. What a
/// folder already holds takes the same.
pub fn allow(path: &Path, accounts: &[(&str, Allowed)]) -> io::Result<()> {
    let entries = entries(accounts, path.is_dir())?;
    let descriptor = Descriptor::parse(&format!("O:BAD:P{entries}"))?;
    let (mut list, mut owner): (*mut ACL, PSID) = (std::ptr::null_mut(), std::ptr::null_mut());
    let (mut present, mut default) = (0, 0);
    // SAFETY: the descriptor is valid and lives until the end of this function; both results point
    // inside it.
    let read = unsafe {
        GetSecurityDescriptorDacl(descriptor.get(), &mut present, &mut list, &mut default) != 0
            && GetSecurityDescriptorOwner(descriptor.get(), &mut owner, &mut default) != 0
    };
    if !read || present == 0 || list.is_null() {
        // Without a list everybody could do everything.
        return Err(io::ErrorKind::InvalidData.into());
    }
    let path = wide_path(path);
    // SAFETY: `path` is zero-terminated; `list` and `owner` live as long as `descriptor`.
    succeeded(unsafe {
        SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            owner,
            std::ptr::null_mut(),
            list,
            std::ptr::null(),
        )
    })
}

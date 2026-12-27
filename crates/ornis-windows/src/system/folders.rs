//! The folders of the installation: where the system wants them, who owns one and who may do what
//! in it (PRC-5.4, PRC-5.9).

use super::accounts::{own_sid, sid_of_account, text_of_sid};
use super::descriptor::Descriptor;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows_sys::Win32::Security::Authorization::{
    GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW, SetSecurityInfo,
};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SetKernelObjectSecurity,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_Windows, SHGetKnownFolderPath,
};
use windows_sys::core::GUID;

/// Read, list and run.
const READ: &str = "0x1200a9";
/// Read, write, make and run, but not delete: what an account may do with a folder of its own, so
/// that it cannot take the folder itself away.
const WRITE_HERE: &str = "0x1201bf";
/// The same and delete: what it may do with everything inside.
const WRITE_INSIDE: &str = "0x1301bf";

/// The list of who may do what, without anything of the folder above.
const LIST: u32 = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;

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

/// The folder of Windows itself.
pub fn windows_folder() -> io::Result<PathBuf> {
    known_folder(&FOLDERID_Windows)
}

/// `path` as a zero-terminated text.
pub fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The error of a call that returns its status.
pub fn succeeded(status: u32) -> io::Result<()> {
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

/// Let every service of the computer read the file `path`, besides the system, its administrators and
/// this account, which owns it (PRC-5.9, 6).
pub fn let_services_read(path: &Path) -> io::Result<()> {
    let own = own_sid()?;
    let list = format!("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;{WRITE_INSIDE};;;{own})(A;;{READ};;;S-1-5-80-0)");
    set_list(path, &Descriptor::parse(&list)?, false)
}

/// The descriptor of a folder, or of a file, of the administrators of the system, where only the system,
/// them and `accounts` do what is said.
pub fn list_for(accounts: &[(&str, Allowed)], is_folder: bool) -> io::Result<Descriptor> {
    let entries = entries(accounts, is_folder)?;
    Descriptor::parse(&format!("O:BAD:P{entries}"))
}

/// Make `path` of the administrators of the system, and let only the system, them and `accounts`,
/// each named as Windows names it, do what is said: nothing is inherited from the folder above. What a
/// folder already holds takes the same.
pub fn allow(path: &Path, accounts: &[(&str, Allowed)]) -> io::Result<()> {
    set_list(path, &list_for(accounts, path.is_dir())?, true)
}

/// Make `path` of the administrators of the system. What an administrator makes is of that person, or of
/// the administrators, as the computer is configured.
pub fn give_to_the_system(path: &Path) -> io::Result<()> {
    let descriptor = Descriptor::parse("O:BA")?;
    let (mut owner, mut default): (PSID, _) = (std::ptr::null_mut(), 0);
    // SAFETY: the descriptor is valid and lives as long as this function; `owner` points inside it.
    if unsafe { GetSecurityDescriptorOwner(descriptor.get(), &mut owner, &mut default) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let path = wide_path(path);
    // SAFETY: `path` is zero-terminated; `owner` lives as long as `descriptor`; nothing else is given.
    succeeded(unsafe {
        SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            owner,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        )
    })
}

/// The list of `descriptor` and its owner, which is null when it has none. Both point inside it.
fn parts_of(descriptor: &Descriptor) -> io::Result<(*mut ACL, PSID)> {
    let (mut list, mut owner): (*mut ACL, PSID) = (std::ptr::null_mut(), std::ptr::null_mut());
    let (mut present, mut default) = (0, 0);
    // SAFETY: the descriptor is valid and lives as long as this function; both results point inside it.
    let read = unsafe {
        GetSecurityDescriptorDacl(descriptor.get(), &mut present, &mut list, &mut default) != 0
            && GetSecurityDescriptorOwner(descriptor.get(), &mut owner, &mut default) != 0
    };
    if !read || present == 0 || list.is_null() {
        // Without a list everybody could do everything.
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((list, owner))
}

/// Give `path` the list of `descriptor`, and nothing of the folder above, and with `owner` its owner.
fn set_list(path: &Path, descriptor: &Descriptor, owner: bool) -> io::Result<()> {
    let (list, new_owner) = parts_of(descriptor)?;
    let path = wide_path(path);
    // SAFETY: `path` is zero-terminated; `list` and `new_owner` live as long as `descriptor`.
    succeeded(unsafe {
        SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            if owner { LIST | OWNER_SECURITY_INFORMATION } else { LIST },
            new_owner,
            std::ptr::null_mut(),
            list,
            std::ptr::null(),
        )
    })
}

impl Descriptor {
    /// Give the open folder `handle` this owner and this list, and nothing to what is in it: the functions that give a list
    /// by its parts also go through everything inside.
    pub fn give_to_this_alone(&self, handle: HANDLE) -> io::Result<()> {
        // SAFETY: this descriptor is valid, and the caller has `handle` open with the right to change both. With a handle
        // that is not open the call only fails.
        let given = unsafe { SetKernelObjectSecurity(handle, LIST | OWNER_SECURITY_INFORMATION, self.get()) };
        if given == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Give the open file or folder `handle` this owner and this list, and nothing of the folder above.
    pub fn give_to_open(&self, handle: HANDLE) -> io::Result<()> {
        let (list, owner) = parts_of(self)?;
        // SAFETY: the caller has `handle` open with the right to change both; `list` and `owner` live as
        // long as this value. With a handle that is not open the call only fails.
        succeeded(unsafe {
            SetSecurityInfo(
                handle,
                SE_FILE_OBJECT,
                LIST | OWNER_SECURITY_INFORMATION,
                owner,
                std::ptr::null_mut(),
                list,
                std::ptr::null(),
            )
        })
    }
}

//! Folders held open (PRC-5.2, operation 8): while one is, nobody renames it, deletes it or puts another
//! in its place, and what is asked and given is of that folder, never of what has its path meanwhile.

use super::accounts::text_of_sid;
use super::descriptor::Descriptor;
use super::folders::{Allowed, list_for, succeeded, wide_path};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FileBasicInfo, GetDriveTypeW, GetFileInformationByHandle, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
    GetVolumeInformationByHandleW, READ_CONTROL, WRITE_DAC, WRITE_OWNER,
};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

/// What every folder is opened for.
const LOOK: u32 = FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | READ_CONTROL;
/// What one that is given to an account is opened for besides.
const GIVE: u32 = WRITE_DAC | WRITE_OWNER;

/// The flag of a file system that keeps an owner and a list for each file (`FILE_PERSISTENT_ACLS`).
const KEEPS_OWNERS: u32 = 0x8;

/// The disk of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskFormat {
    /// The name that the system gives to its file system, such as `NTFS`, `exFAT` or `FAT32`.
    pub name: String,
    /// Whether it keeps who owns each file, and who may do what with it.
    pub keeps_owners: bool,
}

/// Whether `path` begins with the letter of a disk of this computer. It opens nothing.
pub fn is_in_a_local_disk(path: &Path) -> bool {
    let Some(root) = path.ancestors().last().filter(|root| root.as_os_str().len() == 3) else {
        // Another computer, a device, or no whole path: the root of a disk is a letter and two signs.
        return false;
    };
    // SAFETY: the text is zero-terminated and lives until the call returns.
    let kind = unsafe { GetDriveTypeW(wide_path(root).as_ptr()) };
    matches!(kind, DRIVE_FIXED | DRIVE_REMOVABLE)
}

/// The path that the system gives for the open `file`, without another spelling and without a link.
pub fn path_of(file: &File) -> io::Result<PathBuf> {
    let mut units = vec![0u16; 1024];
    loop {
        let room = u32::try_from(units.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: the file is open, and `units` has the `room` units that the system may write.
        let length = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), units.as_mut_ptr(), room, 0) };
        let length = usize::try_from(length).unwrap_or(0);
        if length == 0 {
            return Err(io::Error::last_os_error());
        }
        if length < units.len() {
            let path = std::ffi::OsString::from_wide(&units[..length]);
            // The system writes the prefix of a path without a limit of its length.
            let plain = path.to_str().and_then(|path| path.strip_prefix(r"\\?\"));
            return Ok(plain.map_or_else(|| PathBuf::from(&path), PathBuf::from));
        }
        units.resize(length + 1, 0);
    }
}

/// How many names the open `file` has: one with more than one may be a file of another folder too.
pub fn names_of(file: &File) -> io::Result<u32> {
    let mut found = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file is open, and `found` receives one structure.
    succeeded_or_last(unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut found) })?;
    Ok(found.nNumberOfLinks)
}

/// When anything of the open `file` changed last, its content or what the system says of it, as the file system counts. An
/// account sets this time less easily than that of the last write.
pub fn change_time_of(file: &File) -> io::Result<i64> {
    let mut found = FILE_BASIC_INFO::default();
    let size = u32::try_from(size_of::<FILE_BASIC_INFO>()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: the file is open, and `found` is one structure of `size` bytes of that class.
    succeeded_or_last(unsafe {
        GetFileInformationByHandleEx(file.as_raw_handle(), FileBasicInfo, (&raw mut found).cast(), size)
    })?;
    Ok(found.ChangeTime)
}

/// The last error of the system when `done` is 0.
fn succeeded_or_last(done: i32) -> io::Result<()> {
    if done == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// A folder held open.
#[derive(Debug)]
pub struct PinnedFolder(File);

impl PinnedFolder {
    /// Open the folder `path`, and itself when it is a link: then it is refused. With `to_give`, its
    /// owner and its list may be changed.
    pub fn open(path: &Path, to_give: bool) -> io::Result<Self> {
        let mut options = OpenOptions::new();
        // Without `FILE_SHARE_DELETE` nobody renames or deletes it while it is open.
        options
            .access_mode(if to_give { LOOK | GIVE } else { LOOK })
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        let folder = Self(options.open(path)?);
        if folder.is_plain()? {
            Ok(folder)
        } else {
            Err(io::ErrorKind::InvalidData.into())
        }
    }

    /// Whether it is a folder and, still, no link of any kind.
    pub fn is_plain(&self) -> io::Result<bool> {
        let found = self.0.metadata()?;
        Ok(found.is_dir() && found.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
    }

    /// The path that the system gives for it.
    pub fn path(&self) -> io::Result<PathBuf> {
        path_of(&self.0)
    }

    /// The format of the disk where it is.
    pub fn disk_format(&self) -> io::Result<DiskFormat> {
        // The longest name that the system gives has 261 units (`MAX_PATH` + 1).
        let (mut name, mut flags) = ([0u16; 261], 0);
        // SAFETY: the folder is open; `flags` receives one number, `name` has the 261 units that are said, and the system
        // accepts none for what is not asked.
        succeeded_or_last(unsafe {
            GetVolumeInformationByHandleW(
                self.0.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut flags,
                name.as_mut_ptr(),
                261,
            )
        })?;
        let name = name.split(|unit| *unit == 0).next().unwrap_or_default();
        Ok(DiskFormat {
            name: String::from_utf16_lossy(name),
            keeps_owners: flags & KEEPS_OWNERS != 0,
        })
    }

    /// The security identifier of its owner, and its list as the system writes it.
    pub fn owner_and_list(&self) -> io::Result<(String, String)> {
        let what = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        let (mut owner, mut descriptor): (PSID, PSECURITY_DESCRIPTOR) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: the folder is open with the right to read both; `descriptor` receives an allocation
        // that holds `owner` and is freed when it drops.
        succeeded(unsafe {
            GetSecurityInfo(
                self.0.as_raw_handle(),
                SE_FILE_OBJECT,
                what,
                &mut owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut descriptor,
            )
        })?;
        let descriptor = Descriptor::of_the_system(descriptor);
        // SAFETY: `owner` points inside `descriptor`, which lives until the end of this function.
        let owner = unsafe { text_of_sid(owner) }?;
        Ok((owner, text_of_list(&descriptor)?))
    }

    /// Give it to the administrators of the system, and let only the system, them and `accounts` do what
    /// is said, as [`allow`](super::folders::allow) does by a path.
    pub fn allow(&self, accounts: &[(&str, Allowed)]) -> io::Result<()> {
        list_for(accounts, true)?.give_to_open(self.0.as_raw_handle())
    }
}

/// The list of who may do what in `descriptor`, as text.
fn text_of_list(descriptor: &Descriptor) -> io::Result<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    let mut length = 0;
    // SAFETY: the descriptor is valid; `text` receives an allocation of `length` units, freed when it
    // drops.
    let written = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor.get(),
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            &mut length,
        )
    };
    if written == 0 {
        return Err(io::Error::last_os_error());
    }
    let _freed = Descriptor::of_the_system(text.cast());
    // SAFETY: the system wrote `length` units there, which live until `_freed` drops.
    let units = unsafe { std::slice::from_raw_parts(text, usize::try_from(length).unwrap_or(0)) };
    Ok(String::from_utf16_lossy(units).trim_end_matches('\0').to_owned())
}

//! Folders held open (PRC-5.2, operation 8): while one is, nobody renames it, deletes it or puts another
//! in its place, and what is asked and given is of that folder, never of what has its path meanwhile.

use super::accounts::{sid_of_account, text_of_sid};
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
use windows_sys::Win32::Security::{
    DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SetKernelObjectSecurity,
};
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

/// Read a file, and nothing more (`FILE_GENERIC_READ`).
const READ: u32 = 0x0012_0089;
/// See what a folder holds and go through it (`FILE_GENERIC_READ | FILE_GENERIC_EXECUTE`).
const LIST_AND_ENTER: u32 = 0x0012_00A9;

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
        owner_and_list_of(&self.0)
    }

    /// Let `account` also see what it holds, and change nothing else: nobody has less, its owner is the same, and no file in it is
    /// touched. It has to be open to be given.
    pub fn let_list(&self, account: &str) -> io::Result<()> {
        let_read(&self.0, account, LIST_AND_ENTER)
    }

    /// Give it to the administrators of the system, and let only the system, them and `accounts` do what
    /// is said, as [`allow`](super::folders::allow) does by a path.
    pub fn allow(&self, accounts: &[(&str, Allowed)]) -> io::Result<()> {
        list_for(accounts, true)?.give_to_open(self.0.as_raw_handle())
    }
}

/// A file held open, that is no link and has no other name: what has one may be a file of another folder.
#[derive(Debug)]
pub struct PinnedFile(File);

impl PinnedFile {
    /// Hold open the file `path`. Whoever holds its folder open too knows that it is the one of that folder.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut options = OpenOptions::new();
        // Without `FILE_FLAG_BACKUP_SEMANTICS` a folder is not opened.
        options
            .access_mode(FILE_READ_ATTRIBUTES | READ_CONTROL | WRITE_DAC)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        let file = options.open(path)?;
        let found = file.metadata()?;
        let is_plain = found.is_file() && found.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0;
        if is_plain && names_of(&file)? == 1 {
            Ok(Self(file))
        } else {
            Err(io::ErrorKind::InvalidData.into())
        }
    }

    /// Let `account` also read it, and change nothing else: nobody has less, and its owner is the same.
    pub fn let_read(&self, account: &str) -> io::Result<()> {
        let_read(&self.0, account, READ)
    }
}

/// Let `account` do `rights` with the open `file` besides what its list says.
fn let_read(file: &File, account: &str, rights: u32) -> io::Result<()> {
    let (_, list) = owner_and_list_of(file)?;
    let Some(list) = with_entry(&list, &sid_of_account(account)?, rights) else {
        return Ok(());
    };
    let descriptor = Descriptor::parse(&list)?;
    // Nothing of the folder above is asked again, and nothing goes to what is inside.
    // SAFETY: the file is open with the right to change its list, and the descriptor is valid until the call returns.
    succeeded_or_last(unsafe {
        SetKernelObjectSecurity(file.as_raw_handle(), DACL_SECURITY_INFORMATION, descriptor.get())
    })
}

/// Where each entry of `entries` begins, and what is between its brackets.
fn split(entries: &str) -> Vec<(usize, &str)> {
    let (mut depth, mut from, mut is_text, mut all) = (0_usize, 0, false, Vec::new());
    for (at, letter) in entries.char_indices() {
        // A condition may hold a text with any sign.
        is_text ^= letter == '"';
        match letter {
            _ if is_text => {}
            '(' => {
                from = if depth == 0 { at } else { from };
                depth += 1;
            }
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    all.push((from, &entries[from + 1..at]));
                }
            }
            _ => {}
        }
    }
    all
}

/// The rights that `text` says: a number, or the names of those that have one. The letters of single rights never have all that reading
/// needs (`SYNCHRONIZE` has none), so they count as nothing.
fn rights_of(text: &str) -> u32 {
    if let Some(number) = text.strip_prefix("0x") {
        return u32::from_str_radix(number, 16).unwrap_or(0);
    }
    let of_name = |name: &[u8]| match name {
        b"FA" | b"GA" => 0x001F_01FF,
        b"FR" | b"GR" => 0x0012_0089,
        b"FW" | b"GW" => 0x0012_0116,
        b"FX" | b"GX" => 0x0012_00A0,
        _ => 0,
    };
    let names = text.as_bytes().chunks(2).map(of_name);
    names.fold(0, |rights, right| rights | right)
}

/// Whether an entry of `list`, as the system writes it, lets the account `sid` do all of `rights` with that file or folder itself.
pub fn lets(list: &str, sid: &str, rights: u32) -> bool {
    split(list).into_iter().any(|(_, entry)| {
        let parts: Vec<&str> = entry.split(';').collect();
        let ["A", flags, given, _, _, account] = parts[..] else {
            return false;
        };
        // One with `IO` is only for what is inside.
        account == sid && !flags.contains("IO") && rights_of(given) & rights == rights
    })
}

/// The list `list` with an entry that lets `sid` do `rights`, after the others of its own, and before those of the folder above, as the
/// system wants them. `None` when one lets it already, and when there is no list: then everybody may do everything.
fn with_entry(list: &str, sid: &str, rights: u32) -> Option<String> {
    let start = list.find('(').unwrap_or(list.len());
    let (flags, entries) = list.split_at(start);
    if lets(entries, sid, rights) || flags.contains("NO_ACCESS_CONTROL") {
        return None;
    }
    // The second part of an entry says whether it came from the folder above.
    let is_from_above = |entry: &str| entry.split(';').nth(1).is_some_and(|flags| flags.contains("ID"));
    let first = split(entries).into_iter().find(|(_, entry)| is_from_above(entry));
    let place = first.map_or(entries.len(), |(from, _)| from);
    // The system keeps that a list follows the folder above only when it is asked to.
    let flags = if flags.contains("AI") && !flags.contains("AR") {
        flags.replacen("AI", "ARAI", 1)
    } else {
        flags.to_owned()
    };
    let (own, above) = entries.split_at(place);
    Some(format!("{flags}{own}(A;;{rights:#x};;;{sid}){above}"))
}

/// The security identifier of the owner of the open `file`, and its list as the system writes it.
fn owner_and_list_of(file: &File) -> io::Result<(String, String)> {
    let what = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let (mut owner, mut descriptor): (PSID, PSECURITY_DESCRIPTOR) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: the file is open with the right to read both; `descriptor` receives an allocation
    // that holds `owner` and is freed when it drops.
    succeeded(unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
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

#[cfg(test)]
mod tests {
    use super::{LIST_AND_ENTER, READ, lets, with_entry};

    const SID: &str = "S-1-5-80-7";

    #[test]
    fn prc_5_2_case_29d_one_entry_is_added_and_every_other_one_stays() {
        for (list, expected) in [
            // Its own ones first, and then those of the folder above.
            (
                "D:AI(D;;FA;;;WD)(A;;FA;;;BA)(A;ID;FA;;;SY)(A;OICIID;FR;;;BU)",
                "D:ARAI(D;;FA;;;WD)(A;;FA;;;BA)(A;;0x120089;;;S-1-5-80-7)(A;ID;FA;;;SY)(A;OICIID;FR;;;BU)",
            ),
            ("D:PAI(A;;FA;;;SY)", "D:PARAI(A;;FA;;;SY)(A;;0x120089;;;S-1-5-80-7)"),
            ("D:P", "D:P(A;;0x120089;;;S-1-5-80-7)"),
            (
                "D:(XA;;FR;;;WD;(@User.a == \"(x\"))(A;ID;FA;;;SY)",
                "D:(XA;;FR;;;WD;(@User.a == \"(x\"))(A;;0x120089;;;S-1-5-80-7)(A;ID;FA;;;SY)",
            ),
        ] {
            assert_eq!(with_entry(list, SID, READ).as_deref(), Some(expected), "{list}");
        }
        assert_eq!(with_entry("D:NO_ACCESS_CONTROL", SID, READ), None);
    }

    /// The system writes the same right with a number or with its name: another look adds nothing.
    #[test]
    fn prc_5_2_case_29d_an_entry_that_is_there_is_found_as_the_system_writes_it() {
        for rights in ["0x120089", "FR", "GR", "0x1201bf", "FA"] {
            let list = format!("D:P(A;;{rights};;;{SID})(A;;FA;;;SY)");
            assert_eq!(with_entry(&list, SID, READ), None, "{list}");
        }
        for rights in ["0x1200a9", "FRFX"] {
            let list = format!("D:P(A;;{rights};;;{SID})");
            assert_eq!(with_entry(&list, SID, LIST_AND_ENTER), None, "{list}");
        }
        for other in [
            "(A;;FR;;;S-1-5-80-77)",
            "(D;;FR;;;S-1-5-80-7)",
            "(A;OICIIO;FR;;;S-1-5-80-7)",
            "(A;;FW;;;S-1-5-80-7)",
        ] {
            assert!(!lets(other, SID, READ), "{other}");
        }
    }
}

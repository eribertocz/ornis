//! Deleting a folder that another account filled (PRC-5.8). Everything is listed, opened and deleted from the open folder
//! that holds it, and never by a path: an account may have a folder of its own open since before, and turn it into a link at
//! any moment, whatever its list says then.

use super::every_file::open_any;
use super::folders::list_for;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_OPEN, FILE_OPEN_FOR_BACKUP_INTENT, FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT, NtCreateFile,
};
use windows_sys::Win32::Foundation::{ERROR_NO_MORE_FILES, HANDLE, RtlNtStatusToDosError, UNICODE_STRING};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO_EX,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_INFO_BY_HANDLE_CLASS, FILE_LIST_DIRECTORY,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FileDispositionInfoEx,
    FileFullDirectoryInfo, FileFullDirectoryRestartInfo, GetFileInformationByHandleEx, READ_CONTROL, SYNCHRONIZE,
    SetFileInformationByHandle, WRITE_DAC, WRITE_OWNER,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

/// What a file or a link is opened for.
const TO_DELETE: u32 = DELETE | FILE_READ_ATTRIBUTES | SYNCHRONIZE;
/// What a folder is opened for: to be closed to its account and listed too.
const TO_EMPTY: u32 = TO_DELETE | FILE_LIST_DIRECTORY | READ_CONTROL | WRITE_DAC | WRITE_OWNER;
/// Others may have it open for anything.
const SHARED: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
/// The words of 8 bytes of one answer with names.
const ANSWER: usize = 8 * 1024;
/// How many names are read at once: an account decides how many there are.
const BATCH: usize = 10_000;

/// Something in a folder, as its name says.
struct Inside {
    /// Its name, as the file system has it: no form of a path takes a letter from it.
    name: Vec<u16>,
    /// Whether it is a folder and no link of any kind.
    is_folder: bool,
}

/// The number of 4 bytes at `place` of `bytes`.
fn number(bytes: &[u8], place: usize) -> Option<usize> {
    let four = bytes.get(place..place + 4)?.try_into().ok()?;
    usize::try_from(u32::from_ne_bytes(four)).ok()
}

/// Whether `attributes` are those of a folder that is no link.
const fn is_folder(attributes: u32) -> bool {
    attributes & FILE_ATTRIBUTE_DIRECTORY != 0 && attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0
}

/// The entries of one answer: `FILE_FULL_DIR_INFO`, one after the other. The two names of every folder are left out.
fn entries(bytes: &[u8]) -> Option<Vec<Inside>> {
    let (mut found, mut start) = (Vec::new(), 0);
    loop {
        let entry = bytes.get(start..)?;
        let (next, attributes, length) = (number(entry, 0)?, number(entry, 56)?, number(entry, 60)?);
        let units = entry.get(68..68 + length)?.as_chunks::<2>().0;
        let name: Vec<u16> = units.iter().map(|unit| u16::from_ne_bytes(*unit)).collect();
        let dot = u16::from(b'.');
        if name != [dot] && name != [dot, dot] {
            let is_folder = is_folder(u32::try_from(attributes).ok()?);
            found.push(Inside { name, is_folder });
        }
        if next == 0 {
            return Some(found);
        }
        start += next;
    }
}

/// The first names in the open `folder`.
fn names(folder: &File) -> io::Result<Vec<Inside>> {
    let mut answer = vec![0_u64; ANSWER];
    let size = u32::try_from(ANSWER * 8).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut class: FILE_INFO_BY_HANDLE_CLASS = FileFullDirectoryRestartInfo;
    let mut found = Vec::new();
    while found.len() < BATCH {
        let (handle, room) = (folder.as_raw_handle(), answer.as_mut_ptr().cast());
        // SAFETY: the folder is open to be listed, and `answer` has the `size` bytes that the system may write, aligned to
        // the 8 bytes that its entries need.
        let read = unsafe { GetFileInformationByHandleEx(handle, class, room, size) };
        if read == 0 {
            let error = io::Error::last_os_error();
            let is_end = error.raw_os_error() == Some(ERROR_NO_MORE_FILES.cast_signed());
            return if is_end { Ok(found) } else { Err(error) };
        }
        let bytes: Vec<u8> = answer.iter().flat_map(|word| word.to_ne_bytes()).collect();
        found.extend(entries(&bytes).ok_or(io::ErrorKind::InvalidData)?);
        class = FileFullDirectoryInfo;
    }
    Ok(found)
}

/// Open what has the `name` in the open `folder` for `access`: itself, when it is a link.
fn open_inside(folder: &File, name: &[u16], access: u32) -> io::Result<File> {
    let too_long = |_| io::Error::from(io::ErrorKind::InvalidInput);
    let length = u16::try_from(name.len() * 2).map_err(too_long)?;
    let name = UNICODE_STRING {
        Length: length,
        MaximumLength: length,
        Buffer: name.as_ptr().cast_mut(),
    };
    let what = OBJECT_ATTRIBUTES {
        Length: u32::try_from(size_of::<OBJECT_ATTRIBUTES>()).map_err(too_long)?,
        RootDirectory: folder.as_raw_handle(),
        ObjectName: &name,
        Attributes: 0,
        SecurityDescriptor: std::ptr::null(),
        SecurityQualityOfService: std::ptr::null(),
    };
    let (mut handle, mut done): (HANDLE, _) = (std::ptr::null_mut(), IO_STATUS_BLOCK::default());
    let options = FILE_OPEN_REPARSE_POINT | FILE_OPEN_FOR_BACKUP_INTENT | FILE_SYNCHRONOUS_IO_NONALERT;
    // SAFETY: `what` and the name that it points to live until the call returns, and the system does not write in the name;
    // the folder is open; `handle` and `done` receive one value each, and there are no extended attributes.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            access,
            &what,
            &mut done,
            std::ptr::null(),
            0,
            SHARED,
            FILE_OPEN,
            options,
            std::ptr::null(),
            0,
        )
    };
    if status < 0 {
        // SAFETY: the call takes a number and gives another.
        let error = unsafe { RtlNtStatusToDosError(status) };
        return Err(io::Error::from_raw_os_error(error.cast_signed()));
    }
    // SAFETY: the call above gave a handle that nobody else has.
    Ok(File::from(unsafe { OwnedHandle::from_raw_handle(handle) }))
}

/// Delete the open `file`, folder or link, also when it says that it is only to be read: its name goes at once, whoever else
/// has it open.
fn delete(file: &File) -> io::Result<()> {
    let how = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_FLAG_DELETE
            | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS
            | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
    };
    let size = u32::try_from(size_of::<FILE_DISPOSITION_INFO_EX>()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: the file is open to be deleted, and `how` is one structure of `size` bytes of that class.
    let deleted = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfoEx,
            (&raw const how).cast(),
            size,
        )
    };
    if deleted == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Delete `path`, whose parent only the system writes, with everything in it: at most `most` things, because an account may
/// make them as fast as they go, and the next call goes on. No link is followed, and what is not there is deleted already.
/// Each folder is closed to every account but the system before what is in it is looked at.
pub fn remove_tree(path: &Path, most: usize) -> io::Result<()> {
    remove(path, most, &|| {})
}

/// The same, which does `then` between the closing of a folder and the look at it.
fn remove(path: &Path, most: usize, then: &dyn Fn()) -> io::Result<()> {
    let top = open_any(|| {
        let mut options = OpenOptions::new();
        options.access_mode(TO_EMPTY).share_mode(SHARED);
        options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        options.open(path)
    });
    let top = match top {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        top => top?,
    };
    let close = |folder: &File| list_for(&[], true)?.give_to_this_alone(folder.as_raw_handle());
    let begin = |file: File, levels: &mut Vec<(File, Vec<Inside>)>| {
        // What is open now, and not what the list of names said.
        if is_folder(file.metadata()?.file_attributes()) {
            close(&file)?;
            then();
            levels.push((file, Vec::new()));
            Ok(())
        } else {
            delete(&file)
        }
    };
    let (mut left, mut levels) = (most, Vec::new());
    begin(top, &mut levels)?;
    while let Some((folder, found)) = levels.last_mut() {
        let Some(inside) = found.pop() else {
            *found = names(folder)?;
            if found.is_empty() {
                delete(folder)?;
                levels.pop();
            }
            continue;
        };
        left = left.checked_sub(1).ok_or(io::ErrorKind::ResourceBusy)?;
        let access = if inside.is_folder { TO_EMPTY } else { TO_DELETE };
        match open_any(|| open_inside(folder, &inside.name, access)) {
            // It went away by itself.
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            file => begin(file?, &mut levels)?,
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use windows_sys::Win32::Foundation::GENERIC_WRITE;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;

    fn new_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ornis-removal-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("made");
        // Without the prefix of a path without a limit, which a junction does not take.
        let whole = std::fs::canonicalize(folder).expect("there").display().to_string();
        PathBuf::from(whole.trim_start_matches(r"\\?\"))
    }

    /// Turn the open, empty `folder` into a junction to `target`; whether the system did it.
    fn turn(folder: &File, target: &Path) -> bool {
        let real: Vec<u16> = format!(r"\??\{}", target.display()).encode_utf16().collect();
        let length = u16::try_from(real.len() * 2).expect("short");
        // The tag of a junction, the length of the rest, and where its two names are: the second one is empty.
        let mut data: Vec<u8> = 0xA000_0003_u32.to_ne_bytes().to_vec();
        for number in [length + 12, 0, 0, length, length + 2, 0] {
            data.extend(number.to_ne_bytes());
        }
        data.extend(real.iter().flat_map(|unit| unit.to_ne_bytes()));
        data.extend([0; 4]);
        let mut returned = 0;
        // SAFETY: the folder is open to be written; `data` lives until the call returns and has the length that is said;
        // nothing is written back.
        let turned = unsafe {
            DeviceIoControl(
                folder.as_raw_handle(),
                FSCTL_SET_REPARSE_POINT,
                data.as_ptr().cast(),
                u32::try_from(data.len()).expect("short"),
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        turned != 0
    }

    /// An account has an empty folder of its own open, and turns it into a link once it is closed to it.
    #[test]
    fn prc_5_8_a_folder_that_becomes_a_junction_through_an_older_handle_never_leads_out() {
        let (folder, target) = (new_folder("turned"), new_folder("target"));
        std::fs::create_dir_all(target.join("inside")).expect("made");
        std::fs::write(target.join(r"inside\key"), "kept").expect("written");
        let mut options = OpenOptions::new();
        options.access_mode(GENERIC_WRITE).share_mode(SHARED);
        options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        // Once the folder above is closed, and once it is closed itself.
        for closing in 1..=2 {
            std::fs::create_dir_all(folder.join("own")).expect("made");
            let own = options.open(folder.join("own")).expect("open");
            let (closings, is_turned) = (std::cell::Cell::new(0), std::cell::Cell::new(false));
            let then = || {
                closings.set(closings.get() + 1);
                if closings.get() == closing {
                    is_turned.set(turn(&own, &target));
                }
            };
            assert_eq!(remove(&folder, 100, &then).map_err(|error| error.kind()), Ok(()));
            assert!(is_turned.get(), "the older handle still has its rights");
            drop(own);
            assert!(!folder.exists());
            assert_eq!(std::fs::read(target.join(r"inside\key")).expect("there"), b"kept");
        }
        // The same when it is one from the beginning.
        std::fs::create_dir_all(folder.join("own")).expect("made");
        let own = options.open(folder.join("own")).expect("open");
        assert!(turn(&own, &target));
        drop(own);
        remove_tree(&folder, 100).expect("removed");
        assert_eq!(std::fs::read(target.join(r"inside\key")).expect("there"), b"kept");
        remove_tree(&target, 100).expect("removed");
        assert!(!target.exists());
        remove_tree(&target, 100).expect("already");
    }

    /// Names that the short form of a path takes for others.
    #[test]
    fn prc_5_8_names_that_end_in_a_dot_or_a_space_are_deleted_and_the_work_has_an_end() {
        let folder = new_folder("names");
        let whole = |name: &str| PathBuf::from(format!(r"\\?\{}\{name}", folder.display()));
        for name in ["a", "a.", "a ", "b."] {
            std::fs::create_dir(whole(name)).expect("made");
            std::fs::write(whole(&format!(r"{name}\copy. ")), "copy").expect("written");
        }
        assert_eq!(
            remove_tree(&folder, 3).map_err(|error| error.kind()),
            Err(io::ErrorKind::ResourceBusy)
        );
        remove_tree(&folder, 100).expect("the next one goes on");
        assert!(!folder.exists());
    }
}

//! The free room of a disk (PRC-8.2) and a durable rename (PRC-7.7).

use std::fs::File;
use std::io;
use std::mem::offset_of;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::GENERIC_WRITE;
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_RENAME_INFO,
    FILE_SHARE_READ, FileDispositionInfo, FileRenameInfo, GetDiskFreeSpaceExW, MOVE_FILE_FLAGS,
    MOVEFILE_DELAY_UNTIL_REBOOT, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    SetFileInformationByHandle,
};

/// Replace the file that has the name, and return only once the new name is on the disk.
const DURABLE_RENAME: MOVE_FILE_FLAGS = MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH;

/// `path` as a zero-terminated text.
fn text_of(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The bytes that this account may still write on the disk of `folder`, and the size of the disk.
pub fn disk_room(folder: &Path) -> io::Result<(u64, u64)> {
    let path = text_of(folder);
    let (mut free, mut total) = (0, 0);
    // SAFETY: `path` is a zero-terminated text that lives until the call returns, `free` and
    // `total` receive one number each, and the last argument may be null.
    let read = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((free, total))
}

/// Give the file `from` the name `to`, on the same disk, in the place of the file that had it, also
/// while that one is open to be read. The new name is on the disk when it returns.
pub fn rename_durably(from: &Path, to: &Path) -> io::Result<()> {
    let (old, new) = (text_of(from), text_of(to));
    // SAFETY: both texts are zero-terminated and live until the call returns.
    let renamed = unsafe { MoveFileExW(old.as_ptr(), new.as_ptr(), DURABLE_RENAME) };
    if renamed != 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.kind() != io::ErrorKind::PermissionDenied {
        return Err(error);
    }
    // `MoveFileExW` may refuse a file that is open. The standard library then renames as POSIX
    // does, which takes the name from an open file, but does not wait for the disk: a flush of the
    // file, which writes the journal of the file system up to the rename, does.
    std::fs::rename(from, to)?;
    std::fs::OpenOptions::new().write(true).open(to)?.sync_all()
}

/// A new file held open, that nobody else renames nor deletes: while it is there, its folder is not empty, and only an empty
/// one can become a link.
#[derive(Debug)]
pub struct HeldFile(File);

impl HeldFile {
    /// Make the file `path`, which nothing has.
    pub fn create(path: &Path) -> io::Result<Self> {
        let mut options = std::fs::OpenOptions::new();
        // The right to delete it is also that to give it another name.
        options
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_WRITE | DELETE)
            .share_mode(FILE_SHARE_READ);
        Ok(Self(options.open(path)?))
    }

    /// Open the file `path`, and itself when it is a link, only to look where it is and to delete it.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut options = std::fs::OpenOptions::new();
        options
            .access_mode(DELETE | FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        Ok(Self(options.open(path)?))
    }

    /// Delete it, by what is open and not by its path.
    pub fn delete(self) -> io::Result<()> {
        let information = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        let size = u32::try_from(size_of::<FILE_DISPOSITION_INFO>());
        let size = size.map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let (handle, information) = (self.0.as_raw_handle(), (&raw const information).cast());
        // SAFETY: the file is open with the right to delete it, and `information` has `size` bytes of the class given.
        if unsafe { SetFileInformationByHandle(handle, FileDispositionInfo, information, size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// The open file.
    pub const fn file(&mut self) -> &mut File {
        &mut self.0
    }

    /// Give it the absolute name `to`, on the same disk, in the place of the file that had it. The new name is on the disk
    /// when it returns.
    pub fn rename(self, to: &Path) -> io::Result<()> {
        let name = text_of(to);
        // The structure ends with the first unit of the name, and the others follow it.
        let size = offset_of!(FILE_RENAME_INFO, FileName) + size_of_val(name.as_slice());
        // Eight-byte units, so that the structure is aligned.
        let mut room = vec![0u64; size.div_ceil(8)];
        let information = room.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        let too_long = |_| io::Error::from(io::ErrorKind::InvalidInput);
        let length = u32::try_from((name.len() - 1) * 2).map_err(too_long)?;
        // SAFETY: `room` has `size` zeroed and aligned bytes: the structure, whose zeroes are a right value of each member,
        // and the whole name after it, which is copied inside them.
        unsafe {
            (*information).Anonymous.ReplaceIfExists = 1;
            (*information).FileNameLength = length;
            let start = (&raw mut (*information).FileName).cast::<u16>();
            std::ptr::copy_nonoverlapping(name.as_ptr(), start, name.len());
        }
        let size = u32::try_from(size).map_err(too_long)?;
        let handle = self.0.as_raw_handle();
        // SAFETY: the file is open with the right to delete it, and `room` has `size` bytes of the class given.
        let renamed = unsafe { SetFileInformationByHandle(handle, FileRenameInfo, room.as_ptr().cast(), size) };
        if renamed == 0 {
            return Err(io::Error::last_os_error());
        }
        // The flush of the file writes the journal of the file system up to the rename.
        self.0.sync_all()
    }
}

/// Delete `folder` with everything in it. A file that a program that runs does not let go is moved to a new
/// folder beside `folder` and deleted at the next start of the computer, under that name: what is
/// installed again meanwhile, in the same place, stays. No link is followed.
pub fn delete_or_set_aside(folder: &Path) -> io::Result<()> {
    let first = match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => error,
        _ => return Ok(()),
    };
    let (Some(parent), Some(name)) = (folder.parent(), folder.file_name()) else {
        return Err(first);
    };
    let aside = new_folder(parent, &format!("{}.removed", name.to_string_lossy()))?;
    let mut files = Vec::new();
    files_of(folder, &mut files)?;
    for (number, file) in files.iter().enumerate() {
        if std::fs::remove_file(file).is_ok() {
            continue;
        }
        // A program that runs keeps its file, but not the name of it.
        let moved = aside.join(number.to_string());
        std::fs::rename(file, &moved)?;
        delete_at_next_start(&moved)?;
    }
    // Empty now, unless something had to be moved there.
    if std::fs::remove_dir(&aside).is_err() {
        delete_at_next_start(&aside)?;
    }
    std::fs::remove_dir_all(folder)
}

/// Make a folder in `parent` with the first free name that begins with `name`.
fn new_folder(parent: &Path, name: &str) -> io::Result<PathBuf> {
    let mut number = 1u32;
    loop {
        let folder = parent.join(format!("{name}-{number}"));
        match std::fs::create_dir(&folder) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && number < u32::MAX => number += 1,
            made => return made.map(|()| folder),
        }
    }
}

/// Every file under `folder`, and every link, which is not followed.
fn files_of(folder: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files_of(&entry.path(), files)?;
        } else {
            files.push(entry.path());
        }
    }
    Ok(())
}

/// Delete the file or the empty folder `path` at the next start of the computer. The system deletes in the
/// order in which it is asked.
fn delete_at_next_start(path: &Path) -> io::Result<()> {
    let path = text_of(path);
    // SAFETY: `path` is zero-terminated and lives until the call returns; no new name means deletion.
    if unsafe { MoveFileExW(path.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) } == 0 {
        return Err(io::Error::last_os_error());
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

    #[test]
    fn prc_7_7_a_rename_replaces_the_file_and_is_on_the_disk_when_it_returns() {
        assert_eq!(DURABLE_RENAME & MOVEFILE_WRITE_THROUGH, MOVEFILE_WRITE_THROUGH);
        let folder = std::env::temp_dir().join(format!("ornis-windows-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let (new, old) = (folder.join("a.new"), folder.join("a"));
        std::fs::write(&new, b"new").expect("written");
        std::fs::write(&old, b"old").expect("written");
        rename_durably(&new, &old).expect("renamed");
        assert_eq!(std::fs::read(&old).expect("readable"), b"new");
        assert!(rename_durably(&new, &old).is_err());

        // While others have the file open to be read, as `ornis` opens it.
        let readers = [(); 2].map(|()| File::open(&old).expect("readable"));
        std::fs::write(&new, b"newer").expect("written");
        rename_durably(&new, &old).expect("renamed while it is open");
        assert_eq!(std::fs::read(&old).expect("readable"), b"newer");
        for reader in readers {
            assert_eq!(io::read_to_string(reader).expect("readable"), "new");
        }
        std::fs::remove_dir_all(&folder).expect("removed");
    }

    #[test]
    fn dlv_6_11_a_held_file_keeps_its_folder_and_takes_the_name_of_another() {
        use std::io::Write;
        let folder = std::env::temp_dir().join(format!("ornis-held-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let (new, old) = (folder.join("a.new"), folder.join("a name"));
        std::fs::write(&old, b"old").expect("written");
        let mut held = HeldFile::create(&new).expect("made");
        assert!(HeldFile::create(&new).is_err(), "it is there");
        held.file().write_all(b"new").expect("written");
        assert!(std::fs::remove_file(&new).is_err() && std::fs::rename(&new, folder.join("b")).is_err());
        held.rename(&old).expect("renamed");
        assert_eq!(std::fs::read(&old).expect("readable"), b"new");
        assert!(!new.exists());
        // One is deleted by what is open, whatever had its path before.
        assert_eq!(HeldFile::open(&new).expect_err("none").kind(), io::ErrorKind::NotFound);
        let mut held = HeldFile::open(&old).expect("open");
        assert!(held.file().metadata().expect("readable").is_file());
        held.delete().expect("deleted");
        assert!(!old.exists());
        HeldFile::create(&new).expect("made").delete().expect("deleted");
        assert!(!new.exists());
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}

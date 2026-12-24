//! The free room of a disk (PRC-8.2) and a durable rename (PRC-7.7).

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, MOVE_FILE_FLAGS, MOVEFILE_DELAY_UNTIL_REBOOT, MOVEFILE_REPLACE_EXISTING,
    MOVEFILE_WRITE_THROUGH, MoveFileExW,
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
        let readers = [(); 2].map(|()| std::fs::File::open(&old).expect("readable"));
        std::fs::write(&new, b"newer").expect("written");
        rename_durably(&new, &old).expect("renamed while it is open");
        assert_eq!(std::fs::read(&old).expect("readable"), b"newer");
        for reader in readers {
            assert_eq!(io::read_to_string(reader).expect("readable"), "new");
        }
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}

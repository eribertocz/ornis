//! Deleting a folder that another account filled (PRC-5.8).

use crate::error::SystemError;
use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{AtFlags, CWD, Dir, Mode, OFlags, openat, renameat, unlinkat};
use rustix::io::Errno;
use std::ffi::CString;
use std::io::Error;
use std::path::Path;

/// The names in the open folder `folder`.
fn names(folder: &OwnedFd) -> Result<Vec<CString>, Errno> {
    let mut names = Vec::new();
    for entry in Dir::read_from(folder)? {
        let entry = entry?;
        if !matches!(entry.file_name().to_bytes(), b"." | b"..") {
            names.push(entry.file_name().to_owned());
        }
    }
    Ok(names)
}

/// Open the folder `name` of `folder`, unless it is a link.
fn open(folder: impl AsFd, name: impl rustix::path::Arg) -> Result<OwnedFd, Errno> {
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC;
    openat(folder, name, flags, Mode::empty())
}

/// Delete `name` of `folder` when it is no folder: whether it was one, which stays.
fn unlink_file(folder: &OwnedFd, name: &CString) -> Result<bool, Errno> {
    match unlinkat(folder, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(false),
        // Linux says the first and POSIX the second.
        Err(Errno::ISDIR | Errno::PERM) => Ok(true),
        Err(error) => Err(error),
    }
}

/// Move the folder `name` of `from` into `top`, with a name of its own there.
fn lift(from: &OwnedFd, name: &CString, top: &OwnedFd, next: &mut u64) -> Result<(), Errno> {
    loop {
        *next += 1;
        match renameat(from, name, top, format!(".removed-{next}")) {
            // The account that filled the folder used that name.
            Err(Errno::EXIST | Errno::NOTEMPTY | Errno::NOTDIR) => {}
            other => return other,
        }
    }
}

/// Delete everything in `top`. Each folder inside is emptied of its files, and its own folders are moved
/// up: however deep they are, only two are ever open, and no path is ever long.
fn empty(top: &OwnedFd) -> Result<(), Errno> {
    let mut next = 0;
    loop {
        let found = names(top)?;
        if found.is_empty() {
            return Ok(());
        }
        for name in found {
            if !unlink_file(top, &name)? {
                continue;
            }
            let folder = open(top, &name)?;
            for inner in names(&folder)? {
                if unlink_file(&folder, &inner)? {
                    lift(&folder, &inner, top, &mut next)?;
                }
            }
            unlinkat(top, &name, AtFlags::REMOVEDIR)?;
        }
    }
}

/// Delete `path`, whose parent only the system writes, with everything in it: whether it was there. No
/// link is followed. After a cut the next call goes on.
pub(crate) fn remove_tree(path: &Path) -> Result<bool, SystemError> {
    let removed = match open(CWD, path) {
        Err(Errno::NOENT) => return Ok(false),
        // A link or a file with that name.
        Err(Errno::NOTDIR | Errno::LOOP) => unlinkat(CWD, path, AtFlags::empty()),
        Err(error) => Err(error),
        Ok(folder) => empty(&folder).and_then(|()| unlinkat(CWD, path, AtFlags::REMOVEDIR)),
    };
    removed.map_err(Error::from)?;
    Ok(true)
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod tests {
    use super::*;
    use rustix::fs::mkdirat;

    #[test]
    fn prc_5_8_a_folder_of_5000_levels_is_deleted_and_no_link_is_followed() {
        let folder = std::env::temp_dir().join(format!("ornis-removal-{}", std::process::id()));
        let (deep, kept) = (folder.join("deep"), folder.join("kept"));
        std::fs::create_dir_all(&deep).expect("made");
        std::fs::create_dir(&kept).expect("made");
        std::fs::write(kept.join("file"), "kept").expect("written");
        std::os::unix::fs::symlink(&kept, deep.join("link")).expect("a link");
        // Names that the removal itself would use.
        std::fs::write(deep.join(".removed-1"), "").expect("written");
        std::fs::create_dir_all(deep.join(".removed-2/full")).expect("made");
        let mut level = open(CWD, &deep).expect("open");
        for _ in 0..5000 {
            mkdirat(&level, "a", Mode::RWXU).expect("made");
            level = open(&level, "a").expect("open");
        }
        drop(level);
        assert_eq!(remove_tree(&deep), Ok(true));
        assert!(!deep.exists());
        assert_eq!(remove_tree(&deep), Ok(false));
        std::os::unix::fs::symlink(&kept, &deep).expect("a link");
        assert_eq!(remove_tree(&deep), Ok(true));
        assert!(kept.join("file").exists() && !deep.exists());
        std::fs::remove_dir_all(&folder).expect("removed");
    }
}

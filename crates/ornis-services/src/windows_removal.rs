//! Deleting a folder that another account filled, on Windows (PRC-5.8).

use ornis_windows::{PinnedFolder, open_any};
use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

/// The attribute of a link, of any kind (`FILE_ATTRIBUTE_REPARSE_POINT`).
const LINK: u32 = 0x400;
/// How many folders are closed before it is a failure: an account that is taken over may make them as fast as they are.
const MOST: usize = 5_000_000;

/// Open the folder `path` and close it to every account but the system, which from here on may delete everything in it: an
/// account owns what it makes, and may deny it. The folders in it.
fn close(path: &Path) -> std::io::Result<(PinnedFolder, Vec<OsString>)> {
    let folder = open_any(|| PinnedFolder::open(path, true))?;
    folder.close()?;
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        // Of the entry itself, so that a link is only a link.
        let found = entry.metadata()?;
        if found.is_dir() && found.file_attributes() & LINK == 0 {
            folders.push(entry.file_name());
        }
    }
    Ok((folder, folders))
}

/// Close `path` and every folder in it. Each is held open while those in it are closed, so that its path is its own.
fn close_all(path: &Path) -> std::io::Result<()> {
    let mut left = MOST;
    let mut path = path.to_owned();
    let mut levels = vec![close(&path)?];
    while let Some((_, names)) = levels.last_mut() {
        if let Some(name) = names.pop() {
            left = left.checked_sub(1).ok_or(ErrorKind::ResourceBusy)?;
            path.push(name);
            levels.push(close(&path)?);
        } else {
            levels.pop();
            path.pop();
        }
    }
    Ok(())
}

/// Delete the folder `path`, whose parent only the system writes, with everything in it. No link is followed, and one that
/// is not there is deleted already.
pub(crate) fn remove_tree(path: &Path) -> std::io::Result<()> {
    let found = match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        found => found?,
    };
    if found.file_attributes() & LINK != 0 {
        // An account may turn an empty folder of its own into a link: the link goes, not what it leads to.
        return std::fs::remove_dir(path);
    }
    close_all(path)?;
    std::fs::remove_dir_all(path)
}

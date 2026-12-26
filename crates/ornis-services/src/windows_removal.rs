//! Deleting a folder that another account filled, on Windows (PRC-5.8).

use ornis_windows::{PinnedFolder, open_any};
use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

/// The attribute of a link, of any kind (`FILE_ATTRIBUTE_REPARSE_POINT`).
const LINK: u32 = 0x400;
/// How many things are deleted before it is a failure: an account that is taken over may make them as fast as they go. The
/// next call goes on.
const MOST: usize = 5_000_000;

/// Open the folder `path` and close it to every account but the system: an account owns what it makes, and may deny it.
/// Then delete the files and the links in it. The folders in it.
fn empty_of_files(path: &Path, left: &mut usize) -> std::io::Result<(PinnedFolder, Vec<OsString>)> {
    let folder = open_any(|| PinnedFolder::open(path, true))?;
    folder.close()?;
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        *left = left.checked_sub(1).ok_or(ErrorKind::ResourceBusy)?;
        // Of the entry itself, so that a link is only a link.
        let found = entry.metadata()?;
        match (found.is_dir(), found.file_attributes() & LINK != 0) {
            (true, false) => folders.push(entry.file_name()),
            // An account may turn an empty folder of its own into a link: the link goes, not what it leads to.
            (true, true) => open_any(|| std::fs::remove_dir(entry.path()))?,
            (false, _) => open_any(|| std::fs::remove_file(entry.path()))?,
        }
    }
    Ok((folder, folders))
}

/// Delete the empty folder `path`, also one that says that it is only to be read, as any account may make its own say.
fn delete_folder(path: &Path) -> std::io::Result<()> {
    let mut permissions = std::fs::symlink_metadata(path)?.permissions();
    if permissions.readonly() {
        #[allow(
            clippy::permissions_set_readonly_false,
            reason = "on Windows it is the attribute alone, and gives no right to anybody"
        )]
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)?;
    }
    open_any(|| std::fs::remove_dir(path))
}

/// Delete the folder `path`, whose parent only the system writes, with everything in it. No link is followed, and one that
/// is not there is deleted already.
pub(crate) fn remove_tree(path: &Path) -> std::io::Result<()> {
    let found = match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        found => found?,
    };
    if found.file_attributes() & LINK != 0 {
        return std::fs::remove_dir(path);
    }
    let (mut left, mut path) = (MOST, path.to_owned());
    // Each is held open while those in it go, so that its path is its own.
    let mut levels = vec![empty_of_files(&path, &mut left)?];
    while let Some((_, names)) = levels.last_mut() {
        if let Some(name) = names.pop() {
            path.push(name);
            levels.push(empty_of_files(&path, &mut left)?);
        } else {
            // While it is held it cannot go; and only the system puts anything in it any more.
            drop(levels.pop());
            delete_folder(&path)?;
            path.pop();
        }
    }
    Ok(())
}

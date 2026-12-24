//! Files that only the system writes, replaced whole.

use crate::store::{Kept, TrustError};
use std::fs::{DirBuilder, File, OpenOptions, Permissions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The bits of a mode with which another account writes.
const OTHERS_WRITE: u32 = 0o022;

/// The text of the file `path`, or `None` when it does not exist.
pub(crate) fn read(path: &Path) -> Result<Option<String>, TrustError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) if error.kind() == ErrorKind::InvalidData => Err(TrustError::Policy),
        Err(error) => Err(error.into()),
    }
}

/// The same, whatever its bytes are: the comments beside a certificate may be in any encoding, and a certificate is
/// plain text.
pub(crate) fn read_any(path: &Path) -> Result<Option<String>, TrustError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// What writing `after` in `path` changes.
pub(crate) fn plan(path: &Path, after: String) -> Result<Kept, TrustError> {
    let missing = path.ancestors().skip(1).take_while(|folder| !folder.exists());
    let mut folders: Vec<String> = missing.map(|folder| folder.display().to_string()).collect();
    folders.reverse();
    Ok(Kept::File {
        path: path.display().to_string(),
        before: read(path)?,
        after,
        folders,
    })
}

/// Bring the names of the folder of `path` to the disk.
fn sync_folder(path: &Path) -> Result<(), TrustError> {
    let folder = path.parent().unwrap_or(Path::new("/"));
    Ok(File::open(folder)?.sync_all()?)
}

/// Refuse a folder where another account than the system writes: it could change what is trusted.
fn check_folder(path: &Path) -> Result<(), TrustError> {
    let folder = path.parent().unwrap_or(Path::new("/"));
    let found = std::fs::symlink_metadata(folder)?;
    let is_right = found.is_dir() && found.uid() == 0 && found.mode() & OTHERS_WRITE == 0;
    is_right
        .then_some(())
        .ok_or(TrustError::Failed(ErrorKind::PermissionDenied))
}

/// Write `text` in the place of `path`, for everybody to read.
pub(crate) fn write(path: &Path, text: &str) -> Result<(), TrustError> {
    check_folder(path)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".ornis-new");
    let new = path.with_file_name(name);
    match std::fs::remove_file(&new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
    let written = file.write_all(text.as_bytes()).and_then(|()| {
        // The one that was there keeps its mode, and a new one is open to be read.
        let mode = path.metadata().map_or(0o644, |found| found.mode() & 0o777);
        file.set_permissions(Permissions::from_mode(mode))?;
        file.sync_all()
    });
    if let Err(error) = written.and_then(|()| std::fs::rename(&new, path)) {
        let _removed = std::fs::remove_file(&new);
        return Err(error.into());
    }
    sync_folder(path)
}

/// Delete the file `path`. One that does not exist is no error.
fn delete(path: &Path) -> Result<(), TrustError> {
    match std::fs::remove_file(path) {
        Ok(()) => sync_folder(path),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Make the change `kept`.
pub(crate) fn apply(kept: &Kept) -> Result<(), TrustError> {
    let Kept::File {
        path, after, folders, ..
    } = kept
    else {
        return Ok(());
    };
    for folder in folders {
        match DirBuilder::new().mode(0o755).create(folder) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error.into()),
            _ => {}
        }
        // Whatever the mask of this process.
        std::fs::set_permissions(folder, Permissions::from_mode(0o755))?;
    }
    write(Path::new(path), after)
}

/// What gives a file, by its path and its text, without what was added; `None` when nothing of it is there.
type Without<'without> = &'without dyn Fn(&str, &str) -> Result<Option<String>, TrustError>;

/// Undo the change `kept`. When somebody changed the file since, `without` gives it without what was added.
pub(crate) fn undo(kept: &Kept, without: Without<'_>) -> Result<(), TrustError> {
    let Kept::File {
        path,
        before,
        after,
        folders,
    } = kept
    else {
        return Ok(());
    };
    let file = PathBuf::from(path);
    let now = read(&file)?;
    match (now, before) {
        (None, _) => {}
        (Some(now), Some(before)) if now == *before => {}
        (Some(now), before) if now == *after => match before {
            Some(before) => write(&file, before)?,
            None => delete(&file)?,
        },
        (Some(now), _) => {
            match without(path, &now)? {
                // Nothing of a person is left in it.
                Some(text) if text.trim().is_empty() && before.is_none() => delete(&file)?,
                Some(text) => write(&file, &text)?,
                None => {}
            }
        }
    }
    // Only the empty ones go: whatever somebody else put there keeps them.
    for folder in folders.iter().rev() {
        match std::fs::remove_dir(folder) {
            Err(error) if !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty) => {
                return Err(error.into());
            }
            _ => {}
        }
    }
    Ok(())
}

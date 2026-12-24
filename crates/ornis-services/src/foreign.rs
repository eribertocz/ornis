//! Files of an account with fewer rights than the program that reads them (ARC-1.2).

use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Read};
use std::path::Path;

/// The most bytes of such a document: 1 MiB, that of a local call.
pub const FOREIGN_LIMIT: u64 = 1 << 20;

/// The most bytes of a mark: those of the greatest number.
const MARK_LIMIT: u64 = 20;

/// Open the link itself, never what it leads to, and never wait for the other end of a pipe.
#[cfg(unix)]
fn options() -> OpenOptions {
    use rustix::fs::OFlags;
    let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY;
    let mut options = OpenOptions::new();
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, flags.bits().cast_signed());
    options
}

/// Open the link itself, never what it leads to.
#[cfg(windows)]
fn options() -> OpenOptions {
    /// `FILE_FLAG_OPEN_REPARSE_POINT` of the system.
    const OPEN_THE_LINK: u32 = 0x0020_0000;
    let mut options = OpenOptions::new();
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, OPEN_THE_LINK);
    options
}

/// Whether the open `file` is not where `path` says, inside the folder of the installation: an account may
/// turn an empty folder of its own into a link.
#[cfg(windows)]
fn came_through_a_link(file: &File, path: &Path) -> std::io::Result<bool> {
    let own = ornis_windows::data_folder()?.join("Ornis");
    let Ok(rest) = path.strip_prefix(&own) else {
        return Ok(false);
    };
    let real = ornis_windows::PinnedFolder::open(&own, false)?.path()?.join(rest);
    Ok(!ornis_windows::path_of(file)?.as_os_str().eq_ignore_ascii_case(&real))
}

/// The same on the systems where no account replaces a folder of its own: it is in one of the system.
#[cfg(unix)]
#[allow(
    clippy::unnecessary_wraps,
    reason = "it is the other half of the function of Windows, which may fail"
)]
const fn came_through_a_link(_file: &File, _path: &Path) -> std::io::Result<bool> {
    Ok(false)
}

/// Open the regular file `path` of another account; anything else is refused without waiting.
pub fn open_foreign(path: &Path) -> std::io::Result<File> {
    let file = options().read(true).open(path)?;
    let metadata = file.metadata()?;
    if metadata.is_file() && !metadata.is_symlink() && !came_through_a_link(&file, path)? {
        Ok(file)
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

/// The content of the regular file `path`, or `None` when nothing has that name. A link, a pipe, a
/// device or a file of more than `limit` bytes is an error, and never makes the program wait.
pub fn read_foreign(path: &Path, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    let file = match open_foreign(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(Error::from(ErrorKind::FileTooLarge));
    }
    Ok(Some(bytes))
}

/// The number in the small file `path` that a service writes beside its logs (PRC-2.4, PRC-6.1): that of
/// a process, or some bytes. Anything else in its place is none.
pub fn read_mark(path: &Path) -> Option<u64> {
    let mark = read_foreign(path, MARK_LIMIT).ok()??;
    std::str::from_utf8(&mark).ok()?.parse().ok()
}

/// Whether the folder `path` holds anything that is not one of `folders` (PRC-5.9). One that does not
/// exist holds nothing.
pub(crate) fn holds_another(path: &Path, folders: &[ornis_module::Folder]) -> std::io::Result<bool> {
    let entries = match std::fs::read_dir(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?.path();
        if !folders.iter().any(|folder| folder.path == entry) {
            return Ok(true);
        }
    }
    Ok(false)
}

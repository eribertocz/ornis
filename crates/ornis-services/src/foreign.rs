//! Files of an account with fewer rights than the program that reads them (ARC-1.2).

use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Read};
use std::path::Path;

/// The most bytes of such a document: 1 MiB, that of a local call.
pub const FOREIGN_LIMIT: u64 = 1 << 20;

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

/// Open the regular file `path` of another account; anything else is refused without waiting.
pub(crate) fn open_foreign(path: &Path) -> std::io::Result<File> {
    let file = options().read(true).open(path)?;
    let metadata = file.metadata()?;
    if metadata.is_file() && !metadata.is_symlink() {
        Ok(file)
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

/// The content of the regular file `path`, or `None` when nothing has that name. A link, a pipe, a
/// device or a file of more than [`FOREIGN_LIMIT`] bytes is an error, and never makes the program
/// wait.
pub fn read_foreign(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    let file = match open_foreign(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let mut bytes = Vec::new();
    file.take(FOREIGN_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > FOREIGN_LIMIT {
        return Err(Error::from(ErrorKind::FileTooLarge));
    }
    Ok(Some(bytes))
}

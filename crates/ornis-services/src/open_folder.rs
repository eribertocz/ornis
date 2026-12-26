//! What has a name in a folder that is held open.

#[cfg(target_os = "linux")]
use crate::linux_open_folder::OpenFolder;
#[cfg(windows)]
use crate::windows_open_folder::OpenFolder;
use std::ffi::OsString;
use std::fs::{File, Metadata};
use std::io::{ErrorKind, Read};
use std::path::Path;

/// The most folders one inside the other: those of a path of 4 096 bytes.
const DEEPEST: usize = 2048;

/// What a name of a folder is, before it is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    /// A folder.
    Folder,
    /// A regular file.
    File,
    /// A link, a device, a pipe or a socket.
    Other,
}

/// One name of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// It.
    pub name: OsString,
    /// What it is.
    pub kind: NameKind,
    /// Its size, when it is a file.
    pub bytes: u64,
}

/// What says that an open file is still as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    bytes: u64,
    /// When its content changed last.
    written: (i64, i64),
    /// When anything of it changed last, which its account cannot set; `None` where the system has no such time.
    changed: Option<(i64, i64)>,
}

impl Seen {
    #[cfg(target_os = "linux")]
    fn of(found: &Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;
        Self {
            bytes: found.size(),
            written: (found.mtime(), found.mtime_nsec()),
            // Whoever replaces a file whole takes the name of the old one, which is a change of it and not of its content.
            changed: (found.nlink() > 0).then(|| (found.ctime(), found.ctime_nsec())),
        }
    }

    #[cfg(windows)]
    fn of(found: &Metadata) -> Self {
        use std::os::windows::fs::MetadataExt;
        Self {
            bytes: found.file_size(),
            written: (found.last_write_time().cast_signed(), 0),
            changed: None,
        }
    }

    fn is_the_same(self, before: Self) -> bool {
        let is_unchanged = self.changed.is_none() || self.changed == before.changed;
        self.bytes == before.bytes && self.written == before.written && is_unchanged
    }
}

/// A regular file, open, whose account may write in it meanwhile. It reads as many bytes as it had when it was opened.
#[derive(Debug)]
pub struct OpenFile {
    file: File,
    seen: Seen,
    left: u64,
}

impl OpenFile {
    /// The open `file`, which is as `found` says.
    pub(crate) fn new(file: File, found: &Metadata) -> Self {
        let seen = Seen::of(found);
        Self {
            file,
            seen,
            left: seen.bytes,
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) const fn as_file(&self) -> &File {
        &self.file
    }

    /// Its size when it was opened.
    pub const fn bytes(&self) -> u64 {
        self.seen.bytes
    }

    /// Whether everything was read, and nobody changed the file since it was opened.
    pub fn was_read_unchanged(&self) -> std::io::Result<bool> {
        let now = Seen::of(&self.file.metadata()?);
        Ok(self.left == 0 && now.is_the_same(self.seen))
    }
}

impl Read for OpenFile {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        let read = (&mut self.file).take(self.left).read(bytes)?;
        self.left -= read as u64;
        Ok(read)
    }
}

/// The folders in `folder`; the bytes of its files are added to `bytes`.
fn look_in(folder: &OpenFolder, bytes: &mut u64) -> std::io::Result<Vec<OsString>> {
    let mut folders = Vec::new();
    folder.each(&mut |named| {
        match named.kind {
            NameKind::Folder => folders.push(named.name),
            NameKind::File => *bytes = bytes.saturating_add(named.bytes),
            NameKind::Other => {}
        }
        true
    })?;
    Ok(folders)
}

/// The bytes of the files under the folder `path`, whose parent only the system writes. An account may write in it
/// meanwhile: every folder is opened from the one that holds it, no link is followed, and what goes away is not counted.
pub(crate) fn bytes_in(path: &Path) -> std::io::Result<u64> {
    let mut bytes = 0;
    let top = OpenFolder::to_look(path)?;
    let inside = look_in(&top, &mut bytes)?;
    let mut levels = vec![(top, inside)];
    while let Some((folder, names)) = levels.last_mut() {
        let Some(name) = names.pop() else {
            levels.pop();
            continue;
        };
        let inside = folder.folder(&name).and_then(|inner| {
            let inside = look_in(&inner, &mut bytes)?;
            Ok((inner, inside))
        });
        match inside {
            // No backup has what is deeper.
            Ok(level) if levels.len() < DEEPEST => levels.push(level),
            Ok(_) => {}
            // It went away, or is no folder any more.
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidData
                ) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(bytes)
}

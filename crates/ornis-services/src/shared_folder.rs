//! A folder where an account with fewer rights writes too (DLV-6.11): it may put a link, a pipe or another file there at any
//! moment. What is open is what is read and written, and no link is followed.

use std::io::{ErrorKind, Read, Write};
use std::path::Path;

/// A folder of the system held open. The account of a module writes in it, and cannot take it away.
#[derive(Debug)]
pub struct SharedFolder {
    #[cfg(unix)]
    folder: std::os::fd::OwnedFd,
    #[cfg(windows)]
    folder: ornis_windows::PinnedFolder,
    #[cfg(windows)]
    path: std::path::PathBuf,
}

/// The unfinished copy of the file `name`.
fn unfinished(name: &str) -> String {
    format!(".new-{name}")
}

/// At most `limit` bytes of `file`: one with more is refused.
fn read_whole(file: impl Read, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(ErrorKind::FileTooLarge.into());
    }
    Ok(bytes)
}

#[cfg(unix)]
impl SharedFolder {
    /// The account of the folder and its group read and write a file of both.
    const MODE: rustix::fs::Mode = rustix::fs::Mode::RUSR
        .union(rustix::fs::Mode::WUSR)
        .union(rustix::fs::Mode::RGRP)
        .union(rustix::fs::Mode::WGRP);

    /// The folder `path`, which is not a link.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        use rustix::fs::OFlags;
        let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC;
        let folder = rustix::fs::open(path, flags, rustix::fs::Mode::empty())?;
        Ok(Self { folder })
    }

    /// The content of the regular file `name`, or `None` when nothing has that name. A link, a pipe, a device or a file of
    /// more than `limit` bytes is an error, and never makes the program wait.
    pub fn read(&self, name: &str, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
        use rustix::fs::{FileType, OFlags, fstat, openat};
        let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::RDONLY | OFlags::CLOEXEC;
        let file = match openat(&self.folder, name, flags, rustix::fs::Mode::empty()) {
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            other => other?,
        };
        if FileType::from_raw_mode(fstat(&file)?.st_mode) != FileType::RegularFile {
            return Err(ErrorKind::InvalidData.into());
        }
        read_whole(std::fs::File::from(file), limit).map(Some)
    }

    /// Put a file with `bytes` in the place of `name`, in one step and on the disk when it returns. A link that has the name
    /// goes, and what it leads to stays as it is.
    pub fn replace(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        use rustix::fs::{AtFlags, OFlags, fchmod, fsync, openat, renameat, unlinkat};
        let new = unfinished(name);
        match unlinkat(&self.folder, &new, AtFlags::empty()) {
            Ok(()) | Err(rustix::io::Errno::NOENT) => {}
            Err(error) => return Err(error.into()),
        }
        let flags = OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::WRONLY | OFlags::CLOEXEC;
        let file = openat(
            &self.folder,
            &new,
            flags,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )?;
        let mut file = std::fs::File::from(file);
        let written = file
            .write_all(bytes)
            .and_then(|()| Ok(fchmod(&file, Self::MODE)?))
            .and_then(|()| file.sync_all())
            .and_then(|()| Ok(renameat(&self.folder, &new, &self.folder, name)?));
        if written.is_err() {
            let _removed = unlinkat(&self.folder, &new, AtFlags::empty());
        }
        written?;
        Ok(fsync(&self.folder)?)
    }
}

#[cfg(windows)]
impl SharedFolder {
    /// The folder `path`, which is not a link.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let folder = ornis_windows::PinnedFolder::open(path, false)?;
        let path = folder.path()?;
        Ok(Self { folder, path })
    }

    /// Whether the open `file` is `name` in this folder: an account may turn an empty folder of its own into a link.
    fn has(&self, file: &std::fs::File, name: &str) -> std::io::Result<()> {
        let is_there = self.folder.is_plain()? && ornis_windows::path_of(file)? == self.path.join(name);
        is_there.then_some(()).ok_or_else(|| ErrorKind::InvalidData.into())
    }

    /// The content of the regular file `name`, or `None` when nothing has that name. A link, a pipe, a device or a file of
    /// more than `limit` bytes is an error, and never makes the program wait.
    pub fn read(&self, name: &str, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
        let file = match crate::foreign::open_foreign(&self.path.join(name)) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        self.has(&file, name)?;
        read_whole(file, limit).map(Some)
    }

    /// Put a file with `bytes` in the place of `name`, in one step and on the disk when it returns. A link that has the name
    /// goes, and what it leads to stays as it is.
    pub fn replace(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        use ornis_windows::HeldFile;
        let new = unfinished(name);
        let path = self.path.join(&new);
        match HeldFile::open(&path) {
            Ok(mut left) => {
                self.has(left.file(), &new)?;
                left.delete()?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        // While it is held the folder is not empty, so once it is seen here nobody turns the folder into a link.
        let mut held = HeldFile::create(&path)?;
        let written = self
            .has(held.file(), &new)
            .and_then(|()| held.file().write_all(bytes))
            .and_then(|()| held.file().sync_all());
        if let Err(error) = written {
            // By what is open, wherever it is.
            held.delete()?;
            return Err(error);
        }
        held.rename(&self.path.join(name))
    }
}

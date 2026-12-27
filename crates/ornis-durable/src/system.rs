//! A folder of the computer.

use crate::disk::{Disk, DiskError, FileName, Lock, Sync};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Error, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

/// The mode of every file (PRC-7.4): only its account reads and writes it.
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// A folder of the computer, through the standard library. It opens no file through a link, which
/// could lead out of the folder (PRC-7.11).
#[derive(Clone, Debug)]
pub struct SystemDisk {
    folder: PathBuf,
    /// Whether a file may be read through a link.
    reads_links: bool,
    /// Bring a file, or on Unix a folder, to the disk: [`File::sync_all`], which a test observes.
    flush: fn(&File) -> std::io::Result<()>,
}

impl SystemDisk {
    /// The folder `folder`, which already exists.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            reads_links: false,
            flush: File::sync_all,
        }
    }

    /// The folder `folder` of a person, such as that of the configuration, whose files may be links:
    /// they are read, and never written, through them.
    pub fn of_a_person(folder: impl Into<PathBuf>) -> Self {
        Self {
            reads_links: true,
            ..Self::new(folder)
        }
    }

    /// The path of the folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn path(&self, name: &FileName) -> PathBuf {
        self.folder.join(name.as_str())
    }

    /// Make the names of the folder durable. Windows has no such call: there, a rename is durable
    /// by itself, and a name that a deletion or a new file changed is in the journal of the file
    /// system.
    fn sync_names(&self) -> Result<(), DiskError> {
        if cfg!(unix) {
            (self.flush)(&File::open(&self.folder)?)?;
        }
        Ok(())
    }
}

/// How a file is opened to be written: a new one is for this account only (PRC-7.4).
#[cfg(unix)]
fn writing() -> OpenOptions {
    let mut options = OpenOptions::new();
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, FILE_MODE);
    options
}

/// How a file is opened to be written: a new one takes the permissions of its folder.
#[cfg(windows)]
fn writing() -> OpenOptions {
    OpenOptions::new()
}

/// Make `options` open the link itself, which [`open`] then refuses, and never what it leads to.
#[cfg(windows)]
fn without_links(options: &mut OpenOptions) -> &mut OpenOptions {
    /// `FILE_FLAG_OPEN_REPARSE_POINT` of the system.
    const OPEN_THE_LINK: u32 = 0x0020_0000;
    std::os::windows::fs::OpenOptionsExt::custom_flags(options, OPEN_THE_LINK)
}

/// Make the system refuse to open a link with `options`, and never wait for the other end of a pipe.
#[cfg(unix)]
fn without_links(options: &mut OpenOptions) -> &mut OpenOptions {
    use rustix::fs::OFlags;
    let flag = (OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY)
        .bits()
        .cast_signed();
    std::os::unix::fs::OpenOptionsExt::custom_flags(options, flag)
}

/// Whether `error` is that of a link that was not followed.
fn is_of_a_link(error: &Error) -> bool {
    #[cfg(unix)]
    return error.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error());
    #[cfg(windows)]
    {
        let _the_link_opens_and_is_seen_then = error;
        false
    }
}

/// Open the file `path`, which is refused when it is a link (PRC-7.11). What the file holds is as
/// it was: `options` never empty it, because on Windows a link is seen only once it is open.
fn open(options: &mut OpenOptions, path: &Path) -> std::io::Result<File> {
    let file = without_links(options).open(path).map_err(|error| {
        if is_of_a_link(&error) {
            Error::from(ErrorKind::PermissionDenied)
        } else {
            error
        }
    })?;
    if file.metadata()?.is_symlink() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

/// Give a file its mode, whatever the mask of the process took from a new one, or an older program
/// or a person gave.
fn keep_file_private(file: &File) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata = file.metadata()?;
        if metadata.is_file() && metadata.permissions().mode() & 0o777 != FILE_MODE {
            file.set_permissions(std::fs::Permissions::from_mode(FILE_MODE))?;
        }
    }
    #[cfg(windows)]
    let _inherits_the_permissions_of_the_folder = file;
    Ok(())
}

/// Give a file another name, on the disk when it returns on Windows; on Unix the caller flushes
/// the folder.
fn rename_file(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    return ornis_windows::rename_durably(from, to);
    #[cfg(unix)]
    std::fs::rename(from, to)
}

/// The result of an operation on a file that may not exist.
fn found<T>(result: std::io::Result<T>) -> Result<Option<T>, DiskError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

impl Disk for SystemDisk {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        let path = self.path(name);
        let file = if self.reads_links {
            File::open(path)
        } else {
            // The disk may be of anybody: a pipe or a device never ends.
            let is_a_file = |file: &File| file.metadata().is_ok_and(|found| found.is_file());
            let file = open(OpenOptions::new().read(true), &path);
            file.and_then(|file| {
                if is_a_file(&file) {
                    Ok(file)
                } else {
                    Err(ErrorKind::PermissionDenied.into())
                }
            })
        };
        let file = found(file)?;
        Ok(file.map(|file| Box::new(file) as Box<dyn Read + Send>))
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        let mut file = open(writing().write(true).create(true).truncate(false), &self.path(name))?;
        keep_file_private(&file)?;
        if file.metadata()?.len() > 0 {
            file.set_len(0)?;
        }
        file.write_all(bytes)?;
        (self.flush)(&file)?;
        self.sync_names()
    }

    fn overwrite(&self, name: &FileName) -> Result<(), DiskError> {
        let mut file = open(OpenOptions::new().write(true), &self.path(name))?;
        let length = file.metadata()?.len();
        std::io::copy(&mut std::io::repeat(0).take(length), &mut file)?;
        Ok((self.flush)(&file)?)
    }

    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError> {
        let path = self.path(name);
        let existing = found(open(writing().append(true), &path))?;
        let created = existing.is_none();
        let mut file = match existing {
            Some(file) => file,
            None => open(writing().append(true).create(true), &path)?,
        };
        keep_file_private(&file)?;
        file.write_all(bytes)?;
        if sync == Sync::Durable {
            (self.flush)(&file)?;
            if created {
                self.sync_names()?;
            }
        }
        Ok(())
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        let file = open(OpenOptions::new().write(true), &self.path(name))?;
        if length < file.metadata()?.len() {
            file.set_len(length)?;
            (self.flush)(&file)?;
        }
        Ok(())
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        rename_file(&self.path(from), &self.path(to))?;
        self.sync_names()
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        match found(std::fs::remove_file(self.path(name)))? {
            Some(()) => self.sync_names(),
            None => Ok(()),
        }
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&self.folder)? {
            let entry = entry?;
            // The path is read again: the entry of a folder may hold an old size on Windows.
            let Some(metadata) = found(std::fs::symlink_metadata(entry.path()))? else {
                continue;
            };
            let name = entry.file_name().to_str().and_then(FileName::new);
            if let Some(name) = name.filter(|_| metadata.is_file()) {
                files.push((name, metadata.len()));
            }
        }
        files.sort();
        Ok(files)
    }

    fn is_empty(&self) -> Result<bool, DiskError> {
        match std::fs::read_dir(&self.folder)?.next() {
            None => Ok(true),
            Some(entry) => Ok(entry.map(|_| false)?),
        }
    }

    #[cfg(unix)]
    fn keep_private(&self, files: &[FileName]) -> Result<(), DiskError> {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&self.folder)?.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            // Rights that its own account lacks are not given: someone took them.
            let private = std::fs::Permissions::from_mode(mode & 0o700);
            std::fs::set_permissions(&self.folder, private)?;
        }
        for path in files.iter().map(|name| self.path(name)) {
            // Never through a link: it could lead to a file that is not of this folder.
            let metadata = found(std::fs::symlink_metadata(&path))?;
            let file = metadata.filter(std::fs::Metadata::is_file);
            if file.is_some_and(|file| file.permissions().mode() & 0o777 != FILE_MODE) {
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(FILE_MODE))?;
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    fn keep_private(&self, _files: &[FileName]) -> Result<(), DiskError> {
        Ok(())
    }

    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError> {
        // Windows locks only a file opened to read or to write, not one opened only to append.
        let mut options = writing();
        let options = options.read(true).write(true).create(true).truncate(false);
        let file = open(options, &self.path(name))?;
        keep_file_private(&file)?;
        locked(file)
    }
}

/// The lock of an open file, or `None` when another holds it.
fn locked(file: File) -> Result<Option<Lock>, DiskError> {
    match file.try_lock() {
        Ok(()) => Ok(Some(Lock::holding(LockedFile(file)))),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// A locked file, unlocked by name before it is closed. A program that starts has, between its fork
/// and its exec, a copy of every open file, and closing ours alone would leave the lock held by that copy.
struct LockedFile(File);

impl Drop for LockedFile {
    fn drop(&mut self) {
        // When this fails, closing the file still frees the lock, once no copy is left.
        let _closing_frees_it = self.0.unlock();
    }
}

#[cfg(all(test, target_os = "linux"))]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod tests {
    use super::*;
    use crate::document::replace;
    use std::cell::RefCell;
    use std::os::fd::AsRawFd;

    thread_local! {
        /// What was flushed, in order, each with the files of the folder at that moment.
        static FLUSHED: RefCell<Vec<(String, Vec<String>)>> = const { RefCell::new(Vec::new()) };
    }

    /// Note which file or folder is flushed and what the folder held then, and flush it.
    fn observed(file: &File) -> std::io::Result<()> {
        let path = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
        let folder = if path.is_dir() {
            path.clone()
        } else {
            path.with_file_name("")
        };
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let size = entry.metadata()?.len();
            files.push(format!("{} {size}", entry.file_name().to_string_lossy()));
        }
        files.sort();
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        FLUSHED.with_borrow_mut(|flushed| flushed.push((name, files)));
        file.sync_all()
    }

    /// A new folder whose flushes are observed.
    fn observed_disk(test: &str) -> SystemDisk {
        let folder = std::env::temp_dir().join(format!("ornis-durable-{}", std::process::id()));
        let folder = folder.join(test);
        std::fs::create_dir_all(&folder).expect("a folder");
        SystemDisk {
            flush: observed,
            ..SystemDisk::new(folder)
        }
    }

    fn name(text: &str) -> FileName {
        FileName::new(text).expect("a file name")
    }

    /// What `change` flushes, as (what, the files then).
    fn flushed_by(change: impl FnOnce() -> Result<(), DiskError>) -> Vec<(String, Vec<String>)> {
        FLUSHED.with_borrow_mut(Vec::clear);
        change().expect("done");
        FLUSHED.with_borrow_mut(std::mem::take)
    }

    fn step(what: &str, files: &[&str]) -> (String, Vec<String>) {
        (what.to_owned(), files.iter().map(|file| (*file).to_owned()).collect())
    }

    #[test]
    fn prc_7_7_a_replacement_flushes_the_file_then_renames_it_then_flushes_the_folder() {
        let disk = observed_disk("replace");
        std::fs::write(disk.path(&name("a.json")), b"old").expect("written");
        let flushed = flushed_by(|| replace(&disk, &name("a.json"), b"the new"));
        // The name of the unfinished copy is flushed too, before the rename.
        let expected = [
            step("a.json.new", &["a.json 3", "a.json.new 7"]),
            step("replace", &["a.json 3", "a.json.new 7"]),
            step("replace", &["a.json 7"]),
        ];
        assert_eq!(flushed, expected);
        std::fs::remove_dir_all(disk.folder()).expect("removed");
    }

    #[test]
    fn prc_7_7_every_other_change_is_flushed_too_except_the_lines_of_a_log() {
        let disk = observed_disk("change");
        let file = name("b");
        let append = |sync| flushed_by(|| disk.append(&file, b"1234", sync));
        assert_eq!(append(Sync::Durable), [step("b", &["b 4"]), step("change", &["b 4"])]);
        assert_eq!(append(Sync::Durable), [step("b", &["b 8"])]);
        assert_eq!(append(Sync::Later), []);
        assert_eq!(flushed_by(|| disk.truncate(&file, 2)), [step("b", &["b 2"])]);
        assert_eq!(flushed_by(|| disk.remove(&file)), [step("change", &[])]);
        std::fs::remove_dir_all(disk.folder()).expect("removed");
    }

    #[test]
    fn prc_7_7_a_flush_is_that_of_the_system() {
        // The system refuses to flush `/dev/null`, and takes everything else that is done to it:
        // only a call that asks the system for a flush fails.
        let disk = SystemDisk::new("/dev");
        let refused = Err(DiskError::from(ErrorKind::InvalidInput));
        assert_eq!(disk.write(&name("null"), b"x"), refused);
        assert_eq!(disk.append(&name("null"), b"x", Sync::Durable), refused);
        assert_eq!(disk.append(&name("null"), b"x", Sync::Later), Ok(()));
    }
}

#[cfg(all(test, unix))]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod lock_tests {
    use super::*;
    use std::process::{Child, Command};

    /// Ends its child even when the test fails before it does.
    struct Ended(Child);

    impl Drop for Ended {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// A child that lives has a copy of the locked file, as any child has between its fork and its
    /// exec (#280): the lock released here is free at once, and not only when the child ends.
    #[test]
    fn prc_7_6_a_lock_released_is_free_while_a_child_still_has_a_copy_of_its_file() {
        let path = std::env::temp_dir().join(format!("ornis-durable-lock-{}", std::process::id()));
        let opened = || open(writing().write(true).create(true).truncate(false), &path).expect("a file");
        let file = opened();
        let copy = file.try_clone().expect("a copy");
        let lock = locked(file).expect("no failure").expect("the lock");
        let mut child = Ended(Command::new("sleep").arg("60").stdin(copy).spawn().expect("a child"));
        let while_held = locked(opened()).expect("no failure").is_some();
        drop(lock);
        let once_released = locked(opened()).expect("no failure").is_some();
        let lives = child.0.try_wait().expect("its state").is_none();
        drop(child);
        std::fs::remove_file(&path).expect("removed");
        assert_eq!((while_held, once_released, lives), (false, true, true));
    }
}

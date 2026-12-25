//! The interface of a folder of the disk.

use std::fmt;
use std::io::{ErrorKind, Read};

/// The plain name of a file of one folder: letters, digits, `.`, `-` and `_`, never a path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileName(String);

impl FileName {
    /// The name `text`, or `None` when it could leave the folder or differ between systems.
    pub fn new(text: &str) -> Option<Self> {
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_');
        let valid = text.len() <= 200 && text.bytes().all(allowed);
        let ends = |end: Option<char>| end.is_some_and(|end| end != '.');
        (valid && ends(text.chars().next()) && ends(text.chars().last())).then(|| Self(text.to_owned()))
    }

    /// The name of the file.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name of the unfinished copy of this file, while it is replaced.
    pub(crate) fn unfinished(&self) -> Self {
        Self(format!("{}.new", self.0))
    }
}

/// Why the disk did not do what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskError {
    /// The disk, or the part of it the account may use, is full.
    Full,
    /// The account may not do this.
    Refused,
    /// The folder, or the file the call needs, does not exist.
    Missing,
    /// Any other failure of the system.
    Failed(ErrorKind),
}

impl From<ErrorKind> for DiskError {
    fn from(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge => Self::Full,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Self::Refused,
            ErrorKind::NotFound => Self::Missing,
            other => Self::Failed(other),
        }
    }
}

impl From<std::io::Error> for DiskError {
    fn from(error: std::io::Error) -> Self {
        Self::from(error.kind())
    }
}

impl fmt::Display for DiskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full => formatter.write_str("the disk is full"),
            Self::Refused => formatter.write_str("the account may not use the file"),
            Self::Missing => formatter.write_str("the folder or the file does not exist"),
            Self::Failed(kind) => write!(formatter, "the disk failed: {kind}"),
        }
    }
}

impl std::error::Error for DiskError {}

/// Whether bytes added to a file must survive a power cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sync {
    /// They are on the disk when the call returns.
    Durable,
    /// The system writes them when it can: only for logs.
    Later,
}

/// The exclusive use of a folder, given back when it is dropped or its process ends.
pub struct Lock {
    _held: Box<dyn Send>,
}

impl Lock {
    /// A lock held as long as `held` lives.
    pub(crate) fn holding(held: impl Send + 'static) -> Self {
        Self { _held: Box::new(held) }
    }
}

impl fmt::Debug for Lock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Lock")
    }
}

/// One folder of the disk. Except with [`Sync::Later`], what a call did is on the disk when it
/// returns, content and name (PRC-7.7). A power cut during a call leaves a prefix of its bytes, or a rename done or not done.
pub trait Disk: Send + std::marker::Sync {
    /// The content of a file, or `None` when it does not exist.
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError>;

    /// Write a file from its first byte; what it held is lost. To replace a file that matters,
    /// use [`replace`](crate::replace).
    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError>;

    /// Write zeros over every byte that a file has, in its own place: it is never cut, because then the system
    /// could write somewhere else and leave the old bytes on the disk. A disk that cannot do it says so.
    fn overwrite(&self, _name: &FileName) -> Result<(), DiskError> {
        Err(std::io::Error::from(ErrorKind::Unsupported).into())
    }

    /// Add `bytes` at the end of a file, created when it does not exist.
    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError>;

    /// Cut a file to its first `length` bytes.
    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError>;

    /// Give a file another name, replacing in one step the file that had it.
    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError>;

    /// Delete a file; one that does not exist is no error.
    fn remove(&self, name: &FileName) -> Result<(), DiskError>;

    /// The files of the folder and their sizes, in byte order of their names. A file whose name
    /// is not a [`FileName`] is left out.
    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError>;

    /// Whether the folder holds nothing: no file, folder or link, whatever its name.
    fn is_empty(&self) -> Result<bool, DiskError>;

    /// Close the folder, then those of `files` that exist, to every other account (PRC-7.4): on
    /// Linux and macOS, no right of its group or of the others stays, and the files have the mode
    /// `0600`. On Windows the permissions are those the installer gives.
    fn keep_private(&self, files: &[FileName]) -> Result<(), DiskError>;

    /// The exclusive use of the lock file `name`, or `None` while another holder has it.
    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError>;

    /// The whole content of a file, or `None` when it does not exist.
    fn read(&self, name: &FileName) -> Result<Option<Vec<u8>>, DiskError> {
        let Some(mut reader) = self.reader(name)? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }
}

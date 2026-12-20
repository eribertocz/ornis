//! An entry of an archive.

/// What an entry is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
    /// A symbolic link, with its target as the archive writes it.
    SymbolicLink(String),
    /// A hard link of a tar archive, with the path of the entry it names.
    HardLink(String),
    /// Anything else a tar archive can hold, such as a device or a pipe.
    Other,
}

/// An entry the reader accepted: its path as the archive writes it, what it is and its
/// uncompressed size in bytes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    path: String,
    kind: EntryKind,
    size: u64,
}

impl Entry {
    pub(crate) fn new(path: &[u8], kind: EntryKind, size: u64) -> Self {
        Self {
            path: String::from_utf8_lossy(path).into_owned(),
            kind,
            size,
        }
    }

    /// The path, as the archive writes it; bytes that are not UTF-8 are replaced.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What the entry is.
    pub fn kind(&self) -> &EntryKind {
        &self.kind
    }

    /// The uncompressed size of its content, in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// The path without `.` components and empty components: `./bin/x` is `bin/x`, and a
    /// directory `bin/` is `bin`.
    pub fn normalized_path(&self) -> String {
        crate::path::components(&self.path).collect::<Vec<_>>().join("/")
    }
}

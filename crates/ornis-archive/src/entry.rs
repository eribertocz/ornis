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
    start: u64,
    /// The bytes of the path, when they are not UTF-8.
    path_bytes: Option<Box<[u8]>>,
    /// The bytes of the target of the link, when they are not UTF-8.
    target_bytes: Option<Box<[u8]>>,
}

/// The bytes, when they are not UTF-8, so that their text has lost something.
fn not_text(bytes: &[u8]) -> Option<Box<[u8]>> {
    std::str::from_utf8(bytes).is_err().then(|| bytes.into())
}

impl Entry {
    pub(crate) fn new(path: &[u8], kind: EntryKind, size: u64) -> Self {
        Self {
            path: String::from_utf8_lossy(path).into_owned(),
            kind,
            size,
            start: 0,
            path_bytes: not_text(path),
            target_bytes: None,
        }
    }

    /// The entry with the bytes of the target of its link.
    pub(crate) fn with_target(mut self, target: &[u8]) -> Self {
        self.target_bytes = not_text(target);
        self
    }

    /// The entry with the position of its content.
    pub(crate) fn starting_at(mut self, start: u64) -> Self {
        self.start = start;
        self
    }

    /// Where the content starts in a tar archive, in uncompressed bytes from its start; 0 in a
    /// zip archive.
    pub fn start(&self) -> u64 {
        self.start
    }

    /// The path, byte for byte as the archive writes it: two paths that are not UTF-8 may have
    /// the same text.
    pub fn path_bytes(&self) -> &[u8] {
        self.path_bytes.as_deref().unwrap_or(self.path.as_bytes())
    }

    /// The target of a link, byte for byte as a tar archive writes it; `None` for what is not a
    /// link.
    pub fn target_bytes(&self) -> Option<&[u8]> {
        match &self.kind {
            EntryKind::SymbolicLink(target) | EntryKind::HardLink(target) => {
                Some(self.target_bytes.as_deref().unwrap_or(target.as_bytes()))
            }
            EntryKind::File | EntryKind::Directory | EntryKind::Other => None,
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

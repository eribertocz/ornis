//! The release files found in a local directory (DLV-14.2): the regular files at its top level,
//! by name in byte order. Nothing below the top level is a release file.

use ornis_release_files::Sha256;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// A directory of release files: its path and the names of its regular files, sorted by the
/// bytes of their UTF-8 text. A name that is not UTF-8 cannot be a name of DLV-3 and is left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseDirectory {
    path: PathBuf,
    names: Vec<String>,
}

impl ReleaseDirectory {
    /// The release files of this directory, or the error of listing it.
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        let mut names = Vec::new();
        for entry in std::fs::read_dir(&path)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            if let Ok(name) = entry.file_name().into_string() {
                names.push(name);
            }
        }
        names.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
        Ok(Self { path, names })
    }

    /// The path of the directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The names of the release files, in byte order.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Whether a file of this name is in the directory.
    pub fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|present| present == name)
    }

    /// The whole content of one file.
    pub(crate) fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        std::fs::read(self.path.join(name))
    }

    /// One file, opened for reading.
    pub(crate) fn open_file(&self, name: &str) -> io::Result<File> {
        File::open(self.path.join(name))
    }

    /// The SHA-256 of one file, read in pieces.
    pub(crate) fn digest(&self, name: &str) -> io::Result<Sha256> {
        Sha256::of_reader(self.open_file(name)?)
    }
}

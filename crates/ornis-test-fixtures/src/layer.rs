//! One more layer of the image of a fixture release (DLV-3.7).

use crate::archive::{Entry, EntryKind};

/// A layer of an image: its entries in their order, each path and link written byte for byte.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageLayer {
    pub(crate) entries: Vec<Entry>,
    pub(crate) tar: Option<Vec<u8>>,
}

/// A part of an image that a digest covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImagePart {
    /// The manifest, whose digest the index and the sheet give.
    Manifest,
    /// The configuration, whose digest the manifest gives.
    Configuration,
    /// The last layer, whose digest the manifest gives.
    Layer,
    /// The size of the last layer in the manifest.
    LayerSize,
    /// The entry of the last layer in `diff_ids`.
    DiffId,
    /// `diff_ids`, with one entry less.
    MissingDiffId,
    /// `diff_ids`, with one entry more.
    ExtraDiffId,
    /// `oci-layout`, left out.
    LayoutFile,
}

/// A document of an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageDocument {
    /// `index.json`.
    Index,
    /// The manifest.
    Manifest,
    /// The configuration.
    Configuration,
}

impl ImageLayer {
    /// A layer without entries.
    pub fn new() -> Self {
        Self::default()
    }

    /// The layer that is this tar archive, byte for byte.
    pub fn from_tar(tar: &[u8]) -> Self {
        Self {
            entries: Vec::new(),
            tar: Some(tar.to_vec()),
        }
    }

    /// The layer with the entries of another one after its own.
    pub fn with_entries_of(mut self, other: &Self) -> Self {
        self.entries.extend(other.entries.iter().cloned());
        self
    }

    fn with(mut self, path: &str, kind: EntryKind) -> Self {
        self.entries.push(Entry {
            path: path.to_owned(),
            kind,
        });
        self
    }

    /// The layer with a regular file, such as a program or a whiteout `usr/.wh.local`.
    pub fn with_file(self, path: &str, content: &[u8]) -> Self {
        let content = content.to_vec();
        self.with(
            path,
            EntryKind::File {
                content,
                executable: true,
            },
        )
    }

    /// The layer with a directory.
    pub fn with_directory(self, path: &str) -> Self {
        self.with(path, EntryKind::Directory)
    }

    /// The layer with a symbolic link to a target, such as `/usr/share/zoneinfo/UTC`.
    pub fn with_link(self, path: &str, target: &str) -> Self {
        let target = target.to_owned();
        self.with(path, EntryKind::Link { target })
    }

    /// The layer with a hard link to a target.
    pub fn with_hard_link(self, path: &str, target: &str) -> Self {
        let target = target.to_owned();
        self.with(path, EntryKind::HardLink { target })
    }
}

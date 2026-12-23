//! Why an image could not be read.

use ornis_archive::ArchiveError;

/// Why an image could not be read.
#[derive(Debug)]
pub enum ImageError {
    /// The image layout archive, or one of its layers, was refused or could not be read.
    Archive(ArchiveError),
    /// The image layout has no `index.json`, or a document of the layout is not valid.
    Invalid,
    /// The index of the image does not hold the manifest of the digest the sheet gives.
    ManifestNotFound,
    /// The index holds another manifest that may be an image (DLV-3.8).
    AnotherImage,
    /// A blob that the manifest names is not in the layout.
    BlobNotFound,
    /// A manifest, a configuration or a layer is not what its descriptor says, or a layer is not
    /// the one of its `diff_ids` entry (DLV-3.8).
    DigestMismatch,
    /// The path of an entry of a layer passes through a symbolic link (DLV-3.8).
    ThroughLink,
    /// A hard link does not lead to a regular file that its layer already holds (DLV-3.8).
    HardLink,
    /// A key of a document is given twice, or looks like one that the format defines (DLV-3.8).
    AmbiguousKey,
    /// The archive of the image holds a file twice, lacks `oci-layout` or has a file that some
    /// engines read in place of `index.json` (DLV-3.8).
    Layout,
    /// A document of the image has a byte order mark, or something after its end (DLV-3.8).
    Document,
    /// A whiteout has not the form of one, hides what its own layer holds, or is an opaque one after
    /// an entry of its layer under its folder (DLV-3.8).
    Whiteout,
    /// A layer is not of the one form that every reader understands alike (DLV-3.9).
    Ambiguous,
    /// A layer has a media type this reader does not read, such as zstd.
    UnsupportedLayer,
}

impl From<ArchiveError> for ImageError {
    fn from(error: ArchiveError) -> Self {
        Self::Archive(error)
    }
}

impl From<oci_spec::OciSpecError> for ImageError {
    fn from(_: oci_spec::OciSpecError) -> Self {
        Self::Invalid
    }
}

impl ImageError {
    /// Whether the image could be read, and is not the one that the sheet and its own documents
    /// say, or has more than one reading (DLV-2.5, DLV-3.8, DLV-3.9).
    pub fn is_mismatch(&self) -> bool {
        match self {
            Self::ManifestNotFound
            | Self::AnotherImage
            | Self::BlobNotFound
            | Self::DigestMismatch
            | Self::ThroughLink
            | Self::HardLink
            | Self::AmbiguousKey
            | Self::Layout
            | Self::Document
            | Self::Whiteout
            | Self::Ambiguous => true,
            Self::Archive(_) | Self::Invalid | Self::UnsupportedLayer => false,
        }
    }
}

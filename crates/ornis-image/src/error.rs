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
    /// A blob that the manifest names is not in the layout.
    BlobNotFound,
    /// A manifest, a configuration or a layer is not what its descriptor says, or a layer is not
    /// the one of its `diff_ids` entry (DLV-3.8).
    DigestMismatch,
    /// A link leads an entry of a layer to the program or to a folder of its path (DLV-3.8).
    DivertedEntry,
    /// A link on the way of an entry leads to itself, or the chain is too long (DLV-3.8).
    EndlessLink,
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

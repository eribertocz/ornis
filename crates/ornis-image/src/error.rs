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

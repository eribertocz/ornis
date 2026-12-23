//! The files of an OCI image layout archive, found in one pass and read where they are, each
//! verified against the descriptor that names it (DLV-3.8).

use crate::error::ImageError;
use oci_spec::image::Descriptor;
use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, read_tar};
use ornis_release_files::Sha256;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Take};

/// The directory of the blobs of the SHA-256 algorithm.
const BLOBS: &str = "blobs/sha256";

/// Where the content of a file is in the archive.
#[derive(Clone, Copy, Debug)]
struct Span {
    start: u64,
    size: u64,
}

/// The files of an image layout archive.
pub(crate) struct Layout<'a, R> {
    image: &'a mut R,
    files: BTreeMap<String, Span>,
}

/// A reader that tells how many bytes it gave.
struct Position<'a, R> {
    inner: R,
    read: &'a Cell<u64>,
}

impl<R: Read> Read for Position<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        let bytes = u64::try_from(read).unwrap_or(u64::MAX);
        self.read.set(self.read.get().saturating_add(bytes));
        Ok(read)
    }
}

/// The path in the archive of the blob that a descriptor names.
fn blob_path(descriptor: &Descriptor) -> String {
    format!("{BLOBS}/{}", descriptor.digest().digest())
}

impl<'a, R: Read + Seek> Layout<'a, R> {
    /// Finds every regular file of the archive; of a repeated name, the first.
    pub(crate) fn open(image: &'a mut R) -> Result<Self, ImageError> {
        image.seek(SeekFrom::Start(0)).map_err(ArchiveError::from)?;
        let read = Cell::new(0);
        let mut files = BTreeMap::new();
        let mut visit = |entry: &Entry, _: &mut dyn Read| {
            if matches!(entry.kind(), EntryKind::File) {
                let (start, size) = (read.get(), entry.size());
                files.entry(entry.normalized_path()).or_insert(Span { start, size });
            }
            Ok(())
        };
        let archive = Position {
            inner: &mut *image,
            read: &read,
        };
        read_tar(archive, Limits::DLV_14_11, &mut visit)?;
        Ok(Self { image, files })
    }

    /// The content of a file, or `None` when the archive has none at this path.
    pub(crate) fn file(&mut self, path: &str) -> Result<Option<Take<&mut R>>, ImageError> {
        let Some(span) = self.files.get(path) else {
            return Ok(None);
        };
        self.image
            .seek(SeekFrom::Start(span.start))
            .map_err(ArchiveError::from)?;
        Ok(Some(Read::by_ref(self.image).take(span.size)))
    }

    /// The content of a blob, which has already been verified.
    pub(crate) fn blob(&mut self, descriptor: &Descriptor) -> Result<BufReader<Take<&mut R>>, ImageError> {
        let content = self.file(&blob_path(descriptor))?;
        content.map(BufReader::new).ok_or(ImageError::BlobNotFound)
    }

    /// Verifies that the blob a descriptor names has its size and its SHA-256.
    fn verify(&mut self, descriptor: &Descriptor) -> Result<(), ImageError> {
        let content = self.file(&blob_path(descriptor))?.ok_or(ImageError::BlobNotFound)?;
        let size = content.limit();
        let digest = Sha256::of_reader(content).map_err(ArchiveError::from)?;
        if size == descriptor.size() && is_digest(&digest, descriptor.digest().as_ref()) {
            Ok(())
        } else {
            Err(ImageError::DigestMismatch)
        }
    }

    /// The content of a blob, verified before it is read.
    pub(crate) fn verified(&mut self, descriptor: &Descriptor) -> Result<BufReader<Take<&mut R>>, ImageError> {
        self.verify(descriptor)?;
        self.blob(descriptor)
    }
}

/// Whether this text, such as `sha256:…`, is the digest.
pub(crate) fn is_digest(digest: &Sha256, text: &str) -> bool {
    text.strip_prefix("sha256:") == Some(digest.to_hex().as_str())
}

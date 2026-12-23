//! The files of an OCI image layout archive, found in one pass and read where they are, each
//! verified against the descriptor that names it (DLV-3.8).

use crate::error::ImageError;
use crate::path::components;
use oci_spec::image::Descriptor;
use ornis_archive::{ArchiveError, Entry, EntryKind, Limit, Limits, visit_tar};
use ornis_release_files::Sha256;
use std::collections::BTreeMap;
use std::io::{BufReader, Read, Seek, SeekFrom, Take};

/// The directory of the blobs of the SHA-256 algorithm.
const BLOBS: &str = "blobs/sha256";

/// The name of the index of an image layout.
const INDEX: &str = "index.json";
/// The file that says that an archive is an image layout.
const LAYOUT: &str = "oci-layout";
/// The files that some engines read in place of the index.
const OTHER_INDEXES: [&[u8]; 2] = [b"manifest.json", b"repositories"];
/// The largest index, manifest or configuration: 4 MiB, the largest that the engines read. It
/// keeps the memory of the check within DLV-14.11.
const LARGEST_DOCUMENT: u64 = 4 * 1024 * 1024;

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

/// Whether a path of the archive is one that a check may ask for.
fn is_known(path: &str) -> bool {
    path == INDEX || path == LAYOUT || path.strip_prefix(BLOBS).is_some_and(|name| name.len() == 65)
}

/// The content of a document, within the largest one.
fn document(content: Take<impl Read>) -> Result<Vec<u8>, ImageError> {
    if content.limit() > LARGEST_DOCUMENT {
        return Err(ArchiveError::Limit(Limit::Document).into());
    }
    let mut bytes = Vec::new();
    let mut content = content;
    content.read_to_end(&mut bytes).map_err(ArchiveError::from)?;
    Ok(bytes)
}

/// The path in the archive of the blob that a descriptor names.
fn blob_path(descriptor: &Descriptor) -> String {
    format!("{BLOBS}/{}", descriptor.digest().digest())
}

impl<'a, R: Read + Seek> Layout<'a, R> {
    /// Finds the index and the blobs of the archive. It is refused when a path is given twice,
    /// unless both are folders, without `oci-layout`, or with another index (DLV-3.8).
    pub(crate) fn open(image: &'a mut R) -> Result<Self, ImageError> {
        image.seek(SeekFrom::Start(0)).map_err(ArchiveError::from)?;
        let mut folders = BTreeMap::<Vec<u8>, bool>::new();
        let mut files = BTreeMap::new();
        let mut repeated = false;
        let mut another_index = false;
        let mut visit = |entry: &Entry, _: &mut dyn Read| {
            let path = components(entry.path_bytes()).collect::<Vec<_>>().join(&b'/');
            if matches!(entry.kind(), EntryKind::File)
                && let Some(name) = std::str::from_utf8(&path).ok().filter(|name| is_known(name))
            {
                let (start, size) = (entry.start(), entry.size());
                files.insert(name.to_owned(), Span { start, size });
            }
            let folder = matches!(entry.kind(), EntryKind::Directory);
            another_index |= OTHER_INDEXES.contains(&path.as_slice());
            repeated |= folders.insert(path, folder).is_some_and(|before| !(before && folder));
            Ok(())
        };
        visit_tar(&mut *image, Limits::DLV_14_11, &mut visit)?;
        if repeated || another_index || !files.contains_key(LAYOUT) {
            return Err(ImageError::Layout);
        }
        Ok(Self { image, files })
    }

    /// The index of the image.
    pub(crate) fn index(&mut self) -> Result<Vec<u8>, ImageError> {
        document(self.file(INDEX)?.ok_or(ImageError::Invalid)?)
    }

    /// A manifest or a configuration, verified before it is read.
    pub(crate) fn document(&mut self, descriptor: &Descriptor) -> Result<Vec<u8>, ImageError> {
        self.verify(descriptor)?;
        document(self.file(&blob_path(descriptor))?.ok_or(ImageError::BlobNotFound)?)
    }

    /// The content of a file, or `None` when the archive has none at this path.
    fn file(&mut self, path: &str) -> Result<Option<Take<&mut R>>, ImageError> {
        let Some(span) = self.files.get(path) else {
            return Ok(None);
        };
        self.image
            .seek(SeekFrom::Start(span.start))
            .map_err(ArchiveError::from)?;
        Ok(Some(Read::by_ref(self.image).take(span.size)))
    }

    /// The size of the blob that a descriptor names, 0 when the archive has none.
    pub(crate) fn blob_size(&self, descriptor: &Descriptor) -> u64 {
        self.files.get(&blob_path(descriptor)).map_or(0, |span| span.size)
    }

    /// The content of a blob, which has already been verified.
    pub(crate) fn blob(&mut self, descriptor: &Descriptor) -> Result<BufReader<Take<&mut R>>, ImageError> {
        let content = self.file(&blob_path(descriptor))?;
        content.map(BufReader::new).ok_or(ImageError::BlobNotFound)
    }

    /// Verifies that the blob a descriptor names has its size and its SHA-256.
    pub(crate) fn verify(&mut self, descriptor: &Descriptor) -> Result<(), ImageError> {
        let content = self.file(&blob_path(descriptor))?.ok_or(ImageError::BlobNotFound)?;
        let size = content.limit();
        let digest = Sha256::of_reader(content).map_err(ArchiveError::from)?;
        if size == descriptor.size() && is_digest(&digest, descriptor.digest().as_ref()) {
            Ok(())
        } else {
            Err(ImageError::DigestMismatch)
        }
    }
}

/// Whether this text, such as `sha256:…`, is the digest.
pub(crate) fn is_digest(digest: &Sha256, text: &str) -> bool {
    text.strip_prefix("sha256:") == Some(digest.to_hex().as_str())
}

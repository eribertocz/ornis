//! The OCI image layout archive: its index, the manifest the sheet names, its configuration and
//! its layers, each read in one pass over the archive.

use crate::error::ImageError;
use crate::layers::layer_change;
use crate::tree::{ProgramPath, Tree};
use oci_spec::image::{Descriptor, ImageConfiguration, ImageIndex, ImageManifest};
use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, read_tar};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry as MapEntry;
use std::io::{Read, Seek, SeekFrom};

/// The name of the index of an image layout.
const INDEX: &str = "index.json";
/// The directory of the blobs of the SHA-256 algorithm.
const BLOBS: &str = "blobs/sha256";

/// What an image holds, as far as DLV-2.5 needs: the user its configuration runs as and the
/// program at the path asked for, after every layer is applied in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageContents {
    /// `config.User` of the image configuration, `None` when it gives none.
    pub user: Option<String>,
    /// The SHA-256 of the regular file at the program path, `None` when the image has none.
    pub program: Option<ornis_release_files::Sha256>,
}

/// Reads one entry of the layout, by its path, with a reader of its content.
fn read_entry<R: Read + Seek, T>(
    image: &mut R,
    wanted: &str,
    mut read: impl FnMut(&mut dyn Read) -> Result<T, ImageError>,
) -> Result<Option<T>, ImageError> {
    image.seek(SeekFrom::Start(0)).map_err(ArchiveError::from)?;
    let mut found = None;
    let mut failure = None;
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        if found.is_none() && matches!(entry.kind(), EntryKind::File) && entry.normalized_path() == wanted {
            match read(content) {
                Ok(value) => found = Some(value),
                Err(error) => failure = Some(error),
            }
        }
        Ok(())
    };
    read_tar(&mut *image, Limits::DLV_14_11, &mut visit)?;
    failure.map_or(Ok(found), Err)
}

fn blob_path(descriptor: &Descriptor) -> String {
    format!("{BLOBS}/{}", descriptor.digest().digest())
}

/// Reads the image layout archive: the manifest whose digest is `manifest_digest`, such as
/// `sha256:…`, its configuration, and the regular file at `program_path` inside its layers.
pub fn read_image<R: Read + Seek>(
    image: &mut R,
    manifest_digest: &str,
    program_path: &str,
) -> Result<ImageContents, ImageError> {
    let index =
        read_entry(image, INDEX, |content| Ok(ImageIndex::from_reader(content)?))?.ok_or(ImageError::Invalid)?;
    let descriptor = index
        .manifests()
        .iter()
        .find(|descriptor| descriptor.digest().to_string() == manifest_digest)
        .ok_or(ImageError::ManifestNotFound)?;
    let manifest = read_entry(image, &blob_path(descriptor), |content| {
        Ok(ImageManifest::from_reader(content)?)
    })?
    .ok_or(ImageError::BlobNotFound)?;
    let configuration = read_entry(image, &blob_path(manifest.config()), |content| {
        Ok(ImageConfiguration::from_reader(content)?)
    })?
    .ok_or(ImageError::BlobNotFound)?;
    let user = configuration.config().as_ref().and_then(|config| config.user().clone());
    let program = program_in_layers(image, manifest.layers(), program_path)?;
    Ok(ImageContents { user, program })
}

/// The program at the path in the tree that the layers give together, in the order of the
/// manifest (DLV-3.7).
fn program_in_layers<R: Read + Seek>(
    image: &mut R,
    layers: &[Descriptor],
    program_path: &str,
) -> Result<Option<ornis_release_files::Sha256>, ImageError> {
    let path = ProgramPath::new(program_path);
    let mut changes = BTreeMap::new();
    let mut tree = Tree::new(&path);
    for layer in layers {
        let change = match changes.entry(blob_path(layer)) {
            MapEntry::Occupied(read) => read.into_mut(),
            MapEntry::Vacant(unread) => {
                let change = read_entry(image, unread.key(), |content| {
                    layer_change(layer.media_type(), content, &path)
                })?;
                unread.insert(change.ok_or(ImageError::BlobNotFound)?)
            }
        };
        tree.apply(change);
    }
    Ok(tree.program())
}

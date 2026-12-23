//! An image: its index, the manifest the sheet names, its configuration and its layers.

use crate::blobs::Layout;
use crate::error::ImageError;
use crate::image::Image;
use crate::keys;
use crate::layers::Layers;
use crate::path::ProgramPath;
use oci_spec::image::{Descriptor, ImageConfiguration, ImageIndex, ImageManifest};
use ornis_archive::{ArchiveError, Limit, Limits};
use ornis_release_files::Sha256;
use std::io::{Read, Seek};

/// What an image holds, as far as DLV-2.5 needs: the user its configuration runs as and the
/// program at the path asked for, after every layer is applied in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageContents {
    /// `config.User` of the image configuration, `None` when it gives none.
    pub user: Option<String>,
    /// The SHA-256 of the regular file at the program path, `None` when the image has none.
    pub program: Option<Sha256>,
}

/// Reads the image layout archive: the manifest whose digest is `manifest_digest`, such as
/// `sha256:…`, its configuration, and the regular file at `program_path` inside its layers.
pub fn read_image<R: Read + Seek>(
    image: &mut R,
    manifest_digest: &str,
    program_path: &str,
) -> Result<ImageContents, ImageError> {
    let mut layout = Layout::open(image)?;
    let index = layout.index()?;
    keys::check(&index, keys::INDEX)?;
    let index = ImageIndex::from_reader(index.as_slice())?;
    let descriptor = only_image(&index, manifest_digest)?;
    let manifest = layout.document(descriptor)?;
    keys::check(&manifest, keys::MANIFEST)?;
    let manifest = ImageManifest::from_reader(manifest.as_slice())?;
    let configuration = layout.document(manifest.config())?;
    keys::check(&configuration, keys::CONFIGURATION)?;
    let configuration = ImageConfiguration::from_reader(configuration.as_slice())?;
    let user = configuration.config().as_ref().and_then(|config| config.user().clone());
    let diff_ids = configuration.rootfs().diff_ids();
    let program = program_in_layers(&mut layout, manifest.layers(), diff_ids, program_path)?;
    Ok(ImageContents { user, program })
}

/// What the platform of a manifest that is not an image says, such as that of an attestation.
const NO_PLATFORM: &str = "unknown";

/// The manifest of this digest, the only image of the index: any other one says that it has no
/// platform (DLV-3.8).
fn only_image<'a>(index: &'a ImageIndex, manifest_digest: &str) -> Result<&'a Descriptor, ImageError> {
    let manifests = index.manifests();
    let position = manifests
        .iter()
        .position(|descriptor| descriptor.digest().to_string() == manifest_digest)
        .ok_or(ImageError::ManifestNotFound)?;
    let is_another_image = |descriptor: &Descriptor| {
        !descriptor.platform().as_ref().is_some_and(|platform| {
            platform.os().to_string() == NO_PLATFORM && platform.architecture().to_string() == NO_PLATFORM
        })
    };
    let mut others = manifests.iter().enumerate().filter(|(index, _)| *index != position);
    if others.any(|(_, descriptor)| is_another_image(descriptor)) {
        return Err(ImageError::AnotherImage);
    }
    manifests.get(position).ok_or(ImageError::ManifestNotFound)
}

/// The program at the path in the tree that the layers give together, in the order of the
/// manifest (DLV-3.7), each layer the one of its entry of `diff_ids` (DLV-3.8). All the layers
/// together, a repeated one counted each time, keep the limits of one archive, compressed and
/// decompressed (DLV-14.11).
fn program_in_layers<R: Read + Seek>(
    layout: &mut Layout<'_, R>,
    layers: &[Descriptor],
    diff_ids: &[String],
    program_path: &str,
) -> Result<Option<Sha256>, ImageError> {
    let limits = Limits::DLV_14_11;
    if layers.len() > limits.layers() {
        return Err(ArchiveError::Limit(Limit::Layers).into());
    }
    if layers.len() != diff_ids.len() {
        return Err(ImageError::DigestMismatch);
    }
    let compressed = layers
        .iter()
        .fold(0_u64, |total, layer| total.saturating_add(layout.blob_size(layer)));
    if compressed > limits.total_size() {
        return Err(ArchiveError::Limit(Limit::TotalSize).into());
    }
    let path = ProgramPath::new(program_path);
    let mut image = Image::new(&path);
    let mut read = Layers::new(layout, limits);
    for (descriptor, diff_id) in layers.iter().zip(diff_ids) {
        read.apply(descriptor, diff_id, &mut image)?;
    }
    Ok(image.program())
}

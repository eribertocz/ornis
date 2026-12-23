//! An image: its index, the manifest the sheet names, its configuration and its layers.

use crate::blobs::Layout;
use crate::error::ImageError;
use crate::landing::Image;
use crate::layers::{Layer, layer};
use crate::path::ProgramPath;
use oci_spec::image::{Descriptor, ImageConfiguration, ImageIndex, ImageManifest};
use ornis_release_files::Sha256;
use std::collections::BTreeMap;
use std::io::{BufReader, Read, Seek};

/// The name of the index of an image layout.
const INDEX: &str = "index.json";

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
    let index = layout.file(INDEX)?.ok_or(ImageError::Invalid)?;
    let index = ImageIndex::from_reader(BufReader::new(index))?;
    let descriptor = index
        .manifests()
        .iter()
        .find(|descriptor| descriptor.digest().to_string() == manifest_digest)
        .ok_or(ImageError::ManifestNotFound)?;
    let manifest = ImageManifest::from_reader(layout.verified(descriptor)?)?;
    let configuration = ImageConfiguration::from_reader(layout.verified(manifest.config())?)?;
    let user = configuration.config().as_ref().and_then(|config| config.user().clone());
    let diff_ids = configuration.rootfs().diff_ids();
    let program = program_in_layers(&mut layout, manifest.layers(), diff_ids, program_path)?;
    Ok(ImageContents { user, program })
}

/// What makes two descriptors of layers the same, so that a repeated layer is read once.
fn identity(descriptor: &Descriptor) -> String {
    let (digest, size) = (descriptor.digest(), descriptor.size());
    format!("{digest} {size} {}", descriptor.media_type())
}

/// The program at the path in the tree that the layers give together, in the order of the
/// manifest (DLV-3.7), each layer the one of its entry of `diff_ids` (DLV-3.8).
fn program_in_layers<R: Read + Seek>(
    layout: &mut Layout<'_, R>,
    layers: &[Descriptor],
    diff_ids: &[String],
    program_path: &str,
) -> Result<Option<Sha256>, ImageError> {
    if layers.len() != diff_ids.len() {
        return Err(ImageError::DigestMismatch);
    }
    let path = ProgramPath::new(program_path);
    let mut uses = BTreeMap::<String, usize>::new();
    for descriptor in layers {
        *uses.entry(identity(descriptor)).or_default() += 1;
    }
    let mut repeated = BTreeMap::<String, Layer>::new();
    let mut image = Image::new(&path);
    for (descriptor, diff_id) in layers.iter().zip(diff_ids) {
        let identity = identity(descriptor);
        let read = match repeated.remove(&identity) {
            Some(read) => read,
            None => layer(layout, descriptor, &path)?,
        };
        if !read.is(diff_id) {
            return Err(ImageError::DigestMismatch);
        }
        image.apply(&read.entries)?;
        if uses.get(&identity).is_some_and(|uses| *uses > 1) {
            repeated.insert(identity, read);
        }
    }
    Ok(image.program())
}

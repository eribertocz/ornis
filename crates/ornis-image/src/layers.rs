//! One layer of an image: a tar archive, plain or gzip-compressed, read within the limits. Its
//! links may point anywhere, and none is followed nor created (DLV-3.7).

use crate::error::ImageError;
use crate::tree::{LayerChange, Node, ProgramPath};
use oci_spec::image::MediaType;
use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, read_layer, read_layer_gzip};
use ornis_release_files::Sha256;
use std::io::Read;

/// The media type of a gzip-compressed layer written by Docker.
const DOCKER_GZIP_LAYER: &str = "application/vnd.docker.image.rootfs.diff.tar.gzip";

/// Reads one layer and tells what it does to the path of the program.
pub(crate) fn layer_change(
    media_type: &MediaType,
    layer: &mut dyn Read,
    path: &ProgramPath<'_>,
) -> Result<LayerChange, ImageError> {
    let mut change = LayerChange::new(path);
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        change.apply(path, entry.path(), |is_program| {
            Ok::<_, ArchiveError>(match entry.kind() {
                EntryKind::File if is_program => Node::File(Some(Sha256::of_reader(content)?)),
                EntryKind::File => Node::File(None),
                EntryKind::Directory => Node::Directory,
                EntryKind::SymbolicLink(_) | EntryKind::HardLink(_) | EntryKind::Other => Node::Other,
            })
        })
    };
    let gzip = match media_type {
        MediaType::ImageLayerGzip | MediaType::ImageLayerNonDistributableGzip => true,
        MediaType::ImageLayer | MediaType::ImageLayerNonDistributable => false,
        MediaType::Other(other) if other == DOCKER_GZIP_LAYER => true,
        _ => return Err(ImageError::UnsupportedLayer),
    };
    if gzip {
        read_layer_gzip(layer, Limits::DLV_14_11, &mut visit)?;
    } else {
        read_layer(layer, Limits::DLV_14_11, &mut visit)?;
    }
    Ok(change)
}

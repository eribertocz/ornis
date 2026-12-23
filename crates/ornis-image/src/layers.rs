//! One layer of an image: a tar archive, plain or gzip-compressed, read within the limits. Its
//! links may point anywhere, and none is followed on the computer nor created (DLV-3.7).

use crate::blobs::{Layout, is_digest};
use crate::error::ImageError;
use crate::path::ProgramPath;
use crate::tree::Node;
use oci_spec::image::{Descriptor, MediaType};
use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, read_layer, read_layer_gzip, read_layer_stream};
use ornis_release_files::Sha256;
use std::io::{Read, Seek};

/// The media type of a gzip-compressed layer written by Docker.
const DOCKER_GZIP_LAYER: &str = "application/vnd.docker.image.rootfs.diff.tar.gzip";

/// What an entry of a layer puts at its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// A directory, a file or a device.
    Node(Node),
    /// A symbolic link with this target.
    SymbolicLink(Vec<u8>),
    /// A hard link to this path of the image.
    HardLink(Vec<u8>),
}

/// An entry of a layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayerEntry {
    pub(crate) path: Vec<u8>,
    pub(crate) content: Content,
}

/// A layer: its entries in their order, and the SHA-256 of its decompressed stream.
#[derive(Clone, Debug)]
pub(crate) struct Layer {
    pub(crate) entries: Vec<LayerEntry>,
    stream: Sha256,
}

impl Layer {
    /// Whether the layer is the one of this entry of `diff_ids`.
    pub(crate) fn is(&self, diff_id: &str) -> bool {
        is_digest(&self.stream, diff_id)
    }
}

fn is_gzip(media_type: &MediaType) -> Result<bool, ImageError> {
    match media_type {
        MediaType::ImageLayerGzip | MediaType::ImageLayerNonDistributableGzip => Ok(true),
        MediaType::ImageLayer | MediaType::ImageLayerNonDistributable => Ok(false),
        MediaType::Other(other) if other == DOCKER_GZIP_LAYER => Ok(true),
        _ => Err(ImageError::UnsupportedLayer),
    }
}

fn content_of(entry: &Entry, content: &mut dyn Read, program: &ProgramPath<'_>) -> Result<Content, ArchiveError> {
    let target = || entry.target_bytes().unwrap_or_default().to_vec();
    Ok(match entry.kind() {
        EntryKind::File if program.is(entry.path_bytes()) => {
            Content::Node(Node::File(Some(Sha256::of_reader(content)?)))
        }
        EntryKind::File => Content::Node(Node::File(None)),
        EntryKind::Directory => Content::Node(Node::Directory),
        EntryKind::SymbolicLink(_) => Content::SymbolicLink(target()),
        EntryKind::HardLink(_) => Content::HardLink(target()),
        EntryKind::Other => Content::Node(Node::Other),
    })
}

/// Reads the layer that a descriptor names, once its size and its SHA-256 are verified.
pub(crate) fn layer<R: Read + Seek>(
    layout: &mut Layout<'_, R>,
    descriptor: &Descriptor,
    program: &ProgramPath<'_>,
) -> Result<Layer, ImageError> {
    let blob = layout.verified(descriptor)?;
    let gzip = is_gzip(descriptor.media_type())?;
    let limits = Limits::DLV_14_11;
    let mut entries = Vec::new();
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        entries.push(LayerEntry {
            path: entry.path_bytes().to_vec(),
            content: content_of(entry, content, program)?,
        });
        Ok(())
    };
    if gzip {
        read_layer_gzip(blob, limits, &mut visit)?;
    } else {
        read_layer(blob, limits, &mut visit)?;
    }
    let blob = layout.blob(descriptor)?;
    let stream = if gzip {
        read_layer_stream(blob, limits, |stream| Sha256::of_reader(stream))?
    } else {
        Sha256::of_reader(blob).map_err(ArchiveError::from)?
    };
    Ok(Layer { entries, stream })
}

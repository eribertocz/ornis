//! One layer of an image: a tar archive, plain or gzip-compressed, verified against its
//! descriptor and its entry of `diff_ids`, and applied entry by entry (DLV-3.7, DLV-3.8).

use crate::blobs::{Layout, is_digest};
use crate::error::ImageError;
use crate::image::Image;
use oci_spec::image::{Descriptor, MediaType};
use ornis_archive::{ArchiveError, Entry, Limits, Tally, read_layer, read_layer_gzip, read_layer_stream};
use ornis_release_files::Sha256;
use std::io::{Read, Seek};

/// The media type of a gzip-compressed layer written by Docker.
const DOCKER_GZIP_LAYER: &str = "application/vnd.docker.image.rootfs.diff.tar.gzip";

fn is_gzip(media_type: &MediaType) -> Result<bool, ImageError> {
    match media_type {
        MediaType::ImageLayerGzip | MediaType::ImageLayerNonDistributableGzip => Ok(true),
        MediaType::ImageLayer | MediaType::ImageLayerNonDistributable => Ok(false),
        MediaType::Other(other) if other == DOCKER_GZIP_LAYER => Ok(true),
        _ => Err(ImageError::UnsupportedLayer),
    }
}

/// Applies to the image the layer that a descriptor names. The tally is that of every layer of
/// the image (DLV-14.11).
pub(crate) fn apply_layer<R: Read + Seek>(
    layout: &mut Layout<'_, R>,
    (descriptor, diff_id): (&Descriptor, &str),
    tally: &mut Tally,
    image: &mut Image<'_>,
) -> Result<(), ImageError> {
    let blob = layout.verified(descriptor)?;
    let gzip = is_gzip(descriptor.media_type())?;
    let mut refused = None;
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        image.put(entry, content).map_err(|error| {
            refused = Some(error);
            ArchiveError::Ambiguous
        })
    };
    let read = if gzip {
        read_layer_gzip(blob, tally, &mut visit)
    } else {
        read_layer(blob, tally, &mut visit)
    };
    match (read, refused) {
        (_, Some(error)) => return Err(error),
        (Err(ArchiveError::Ambiguous), None) => return Err(ImageError::Ambiguous),
        (read, None) => read?,
    }
    let blob = layout.blob(descriptor)?;
    let stream = if gzip {
        read_layer_stream(blob, Limits::DLV_14_11, |stream| Sha256::of_reader(stream))?
    } else {
        Sha256::of_reader(blob).map_err(ArchiveError::from)?
    };
    if !is_digest(&stream, diff_id) {
        return Err(ImageError::DigestMismatch);
    }
    image.end_layer();
    Ok(())
}

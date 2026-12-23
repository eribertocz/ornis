//! One layer of an image: a tar archive, plain or gzip-compressed, verified against its
//! descriptor and its entry of `diff_ids`, and applied entry by entry (DLV-3.7, DLV-3.8).

use crate::blobs::{Layout, is_digest};
use crate::error::ImageError;
use crate::image::Image;
use oci_spec::image::{Descriptor, MediaType};
use ornis_archive::{ArchiveError, Entry, Limits, Tally, read_layer, read_layer_gzip, read_layer_stream};
use ornis_release_files::Sha256;
use std::collections::BTreeMap;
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

/// The layers of an image, applied one after the other. All of them share the limits of one
/// archive, and the digests of a repeated one are computed once (DLV-14.11).
pub(crate) struct Layers<'a, 'b, R> {
    layout: &'a mut Layout<'b, R>,
    tally: Tally,
    /// The SHA-256 of the decompressed stream of each layer already verified, by what its
    /// descriptor says of it.
    streams: BTreeMap<String, Sha256>,
}

/// What two descriptors of one layer have in common.
fn identity(descriptor: &Descriptor) -> String {
    let (digest, size) = (descriptor.digest(), descriptor.size());
    format!("{digest} {size} {}", descriptor.media_type())
}

impl<'a, 'b, R: Read + Seek> Layers<'a, 'b, R> {
    pub(crate) fn new(layout: &'a mut Layout<'b, R>, limits: Limits) -> Self {
        Self {
            layout,
            tally: Tally::new(limits),
            streams: BTreeMap::new(),
        }
    }

    /// Applies to the image the layer that a descriptor names.
    pub(crate) fn apply(
        &mut self,
        descriptor: &Descriptor,
        diff_id: &str,
        image: &mut Image<'_>,
    ) -> Result<(), ImageError> {
        let identity = identity(descriptor);
        let known = self.streams.get(&identity).copied();
        if known.is_none() {
            self.layout.verify(descriptor)?;
        }
        self.put_entries(descriptor, image)?;
        let stream = match known {
            Some(stream) => stream,
            None => self.stream(descriptor)?,
        };
        self.streams.insert(identity, stream);
        if !is_digest(&stream, diff_id) {
            return Err(ImageError::DigestMismatch);
        }
        image.end_layer()
    }

    fn put_entries(&mut self, descriptor: &Descriptor, image: &mut Image<'_>) -> Result<(), ImageError> {
        let gzip = is_gzip(descriptor.media_type())?;
        let blob = self.layout.blob(descriptor)?;
        let mut refused = None;
        let mut visit = |entry: &Entry, content: &mut dyn Read| {
            image.put(entry, content).map_err(|error| {
                refused = Some(error);
                ArchiveError::Ambiguous
            })
        };
        let read = if gzip {
            read_layer_gzip(blob, &mut self.tally, &mut visit)
        } else {
            read_layer(blob, &mut self.tally, &mut visit)
        };
        match (read, refused) {
            (_, Some(error)) => Err(error),
            (Err(ArchiveError::Ambiguous), None) => Err(ImageError::Ambiguous),
            (read, None) => Ok(read?),
        }
    }

    /// The SHA-256 of the decompressed stream of a layer whose entries were read.
    fn stream(&mut self, descriptor: &Descriptor) -> Result<Sha256, ImageError> {
        let gzip = is_gzip(descriptor.media_type())?;
        let blob = self.layout.blob(descriptor)?;
        Ok(if gzip {
            read_layer_stream(blob, self.tally.limits(), |stream| Sha256::of_reader(stream))?
        } else {
            Sha256::of_reader(blob).map_err(ArchiveError::from)?
        })
    }
}

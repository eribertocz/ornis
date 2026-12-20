//! One layer of an image: a tar archive, plain or gzip-compressed, read within the limits.

use crate::error::ImageError;
use oci_spec::image::MediaType;
use ornis_archive::{Entry, EntryKind, Limits, read_tar, read_tar_gzip};
use ornis_release_files::Sha256;
use std::io::Read;

/// The media type of a gzip-compressed layer written by Docker.
const DOCKER_GZIP_LAYER: &str = "application/vnd.docker.image.rootfs.diff.tar.gzip";
/// The prefix of a whiteout file of the OCI layer format.
const WHITEOUT: &str = ".wh.";
/// The name of the opaque whiteout of a directory.
const OPAQUE: &str = ".wh..wh..opq";

/// What one layer does to the program path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayerOutcome {
    /// The layer holds a regular file there, with this SHA-256.
    Program(Sha256),
    /// The layer holds something else there, such as a link or a directory.
    NotRegular,
    /// The layer removes what the layers below hold there, by a whiteout.
    Removed,
    /// The layer does not touch the path.
    Absent,
}

/// Whether an entry is a whiteout of the program, or an opaque whiteout of its directory.
fn removes(entry_path: &str, program_path: &str) -> bool {
    let (directory, name) = program_path.rsplit_once('/').unwrap_or(("", program_path));
    let join = |file: &str| {
        if directory.is_empty() {
            file.to_owned()
        } else {
            format!("{directory}/{file}")
        }
    };
    entry_path == join(&format!("{WHITEOUT}{name}")) || entry_path == join(OPAQUE)
}

/// Reads one layer and tells what it does to the program path, an absolute path such as
/// `/usr/local/bin/accipiter`.
pub(crate) fn read_layer(
    media_type: &MediaType,
    layer: &mut dyn Read,
    program_path: &str,
) -> Result<LayerOutcome, ImageError> {
    let wanted = program_path.trim_start_matches('/');
    let mut program = None;
    let mut removed = false;
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        let path = entry.normalized_path();
        if path == wanted {
            program = Some(match entry.kind() {
                EntryKind::File => LayerOutcome::Program(Sha256::of_reader(content)?),
                _ => LayerOutcome::NotRegular,
            });
        } else if removes(&path, wanted) {
            removed = true;
        }
        Ok(())
    };
    let gzip = match media_type {
        MediaType::ImageLayerGzip | MediaType::ImageLayerNonDistributableGzip => true,
        MediaType::ImageLayer | MediaType::ImageLayerNonDistributable => false,
        MediaType::Other(other) if other == DOCKER_GZIP_LAYER => true,
        _ => return Err(ImageError::UnsupportedLayer),
    };
    if gzip {
        read_tar_gzip(layer, Limits::DLV_14_11, &mut visit)?;
    } else {
        read_tar(layer, Limits::DLV_14_11, &mut visit)?;
    }
    Ok(match (program, removed) {
        (Some(outcome), _) => outcome,
        (None, true) => LayerOutcome::Removed,
        (None, false) => LayerOutcome::Absent,
    })
}

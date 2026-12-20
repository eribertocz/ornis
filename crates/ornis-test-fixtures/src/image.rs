//! The OCI image layout archive of a Linux platform (DLV-2.5, DLV-3.3).

use crate::archive::{self, Entry};
use crate::checksums::sha256_hex;
use crate::error::FixtureError;
use crate::platform::Platform;
use serde_json::{Value, json};

/// The directory of the main program inside the image.
pub(crate) const PROGRAM_DIRECTORY: &str = "/usr/local/bin";
/// The user the image runs as: not root (DLV-2.5).
pub(crate) const USER: &str = "65532:65532";

const MANIFEST_TYPE: &str = "application/vnd.oci.image.manifest.v1+json";
const CONFIG_TYPE: &str = "application/vnd.oci.image.config.v1+json";
const LAYER_TYPE: &str = "application/vnd.oci.image.layer.v1.tar+gzip";
const INDEX_TYPE: &str = "application/vnd.oci.image.index.v1+json";

/// What an image holds: its main program, its content and the user it runs as.
pub(crate) struct ImageContent<'a> {
    pub(crate) program: &'a str,
    pub(crate) content: &'a [u8],
    pub(crate) user: &'a str,
}

/// An image: the bytes of its layout archive and the digest of its manifest.
pub(crate) struct Image {
    pub(crate) bytes: Vec<u8>,
    pub(crate) manifest_digest: String,
}

fn json_bytes(value: &Value) -> Result<Vec<u8>, FixtureError> {
    Ok(serde_json::to_vec(value)?)
}

fn descriptor(media_type: &str, content: &[u8]) -> Value {
    json!({
        "mediaType": media_type,
        "digest": format!("sha256:{}", sha256_hex(content)),
        "size": content.len(),
    })
}

/// The image of one platform holding the main program at `/usr/local/bin/<program>` and running
/// as the user given.
pub(crate) fn build(platform: Platform, version: &str, held: &ImageContent<'_>) -> Result<Image, FixtureError> {
    let (program, content) = (held.program, held.content);
    let layer_tar = archive::tar(&[Entry::file(
        format!("{}/{program}", PROGRAM_DIRECTORY.trim_start_matches('/')),
        content,
        true,
    )])?;
    let layer = archive::gzip(&layer_tar)?;
    let config = json_bytes(&json!({
        "architecture": platform.oci_architecture(),
        "os": "linux",
        "config": { "User": held.user, "Entrypoint": [format!("{PROGRAM_DIRECTORY}/{program}")] },
        "rootfs": { "type": "layers", "diff_ids": [format!("sha256:{}", sha256_hex(&layer_tar))] },
    }))?;
    let manifest = json_bytes(&json!({
        "schemaVersion": 2,
        "mediaType": MANIFEST_TYPE,
        "config": descriptor(CONFIG_TYPE, &config),
        "layers": [descriptor(LAYER_TYPE, &layer)],
    }))?;
    let mut manifest_descriptor = descriptor(MANIFEST_TYPE, &manifest);
    manifest_descriptor["annotations"] = json!({ "org.opencontainers.image.ref.name": version });
    let index = json_bytes(&json!({
        "schemaVersion": 2,
        "mediaType": INDEX_TYPE,
        "manifests": [manifest_descriptor],
    }))?;
    let blob = |content: &[u8]| Entry::file(format!("blobs/sha256/{}", sha256_hex(content)), content, false);
    let mut blobs = vec![blob(&config), blob(&layer), blob(&manifest)];
    blobs.sort_by(|first, second| first.path.cmp(&second.path));
    let mut entries = vec![
        Entry::file("oci-layout", br#"{"imageLayoutVersion":"1.0.0"}"#.to_vec(), false),
        Entry::file("index.json", index, false),
    ];
    entries.extend(blobs);
    Ok(Image {
        bytes: archive::tar(&entries)?,
        manifest_digest: format!("sha256:{}", sha256_hex(&manifest)),
    })
}

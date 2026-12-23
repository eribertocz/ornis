//! The OCI image layout archive of a Linux platform (DLV-2.5, DLV-3.3).

use crate::archive::{self, Entry};
use crate::checksums::sha256_hex;
use crate::error::FixtureError;
use crate::layer::{ImageLayer, ImagePart};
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

/// What an image holds: its main program, its content, the user it runs as and the layers above
/// the one that holds the program and the parts changed after what covers them is written.
pub(crate) struct ImageContent<'a> {
    pub(crate) program: &'a str,
    pub(crate) content: Vec<u8>,
    pub(crate) user: String,
    pub(crate) layers: Vec<&'a ImageLayer>,
    pub(crate) corrupt: Vec<ImagePart>,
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

/// The tar archives of the layers: the one that holds the main program, then those above it.
fn layer_tars(held: &ImageContent<'_>) -> Result<Vec<Vec<u8>>, FixtureError> {
    let program = Entry::file(
        format!("{}/{}", PROGRAM_DIRECTORY.trim_start_matches('/'), held.program),
        held.content.as_slice(),
        true,
    );
    let mut tars = vec![archive::tar(&[program])?];
    for layer in &held.layers {
        tars.push(archive::tar(&layer.entries)?);
    }
    Ok(tars)
}

impl ImageContent<'_> {
    fn is_corrupt(&self, part: ImagePart) -> bool {
        self.corrupt.contains(&part)
    }

    /// The content of a blob, with its last byte changed when the test asked.
    fn changed(&self, part: ImagePart, content: &[u8]) -> Vec<u8> {
        let mut content = content.to_vec();
        if let Some(last) = content.last_mut().filter(|_| self.is_corrupt(part)) {
            *last ^= 1;
        }
        content
    }
}

fn digest(content: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(content))
}

/// The configuration of the image.
fn configuration(platform: Platform, held: &ImageContent<'_>, tars: &[Vec<u8>]) -> Result<Vec<u8>, FixtureError> {
    let mut diff_ids: Vec<String> = tars.iter().map(|tar| digest(tar)).collect();
    if let Some(last) = diff_ids.last_mut().filter(|_| held.is_corrupt(ImagePart::DiffId)) {
        *last = digest(b"another layer");
    }
    json_bytes(&json!({
        "architecture": platform.oci_architecture(),
        "os": "linux",
        "config": { "User": held.user, "Entrypoint": [format!("{PROGRAM_DIRECTORY}/{}", held.program)] },
        "rootfs": { "type": "layers", "diff_ids": diff_ids },
    }))
}

/// The manifest of the image.
fn manifest(held: &ImageContent<'_>, config: &[u8], layers: &[Vec<u8>]) -> Result<Vec<u8>, FixtureError> {
    let mut descriptors: Vec<Value> = layers.iter().map(|layer| descriptor(LAYER_TYPE, layer)).collect();
    if let Some(last) = descriptors.last_mut().filter(|_| held.is_corrupt(ImagePart::LayerSize)) {
        last["size"] = json!(1);
    }
    json_bytes(&json!({
        "schemaVersion": 2,
        "mediaType": MANIFEST_TYPE,
        "config": descriptor(CONFIG_TYPE, config),
        "layers": descriptors,
    }))
}

/// The blobs of the image, each at the path of its digest, in the order of their paths.
fn blobs(held: &ImageContent<'_>, config: &[u8], manifest: &[u8], layers: &[Vec<u8>]) -> Vec<Entry> {
    let blob =
        |content: &[u8], written: Vec<u8>| Entry::file(format!("blobs/sha256/{}", sha256_hex(content)), written, false);
    let mut blobs = vec![
        blob(config, held.changed(ImagePart::Configuration, config)),
        blob(manifest, held.changed(ImagePart::Manifest, manifest)),
    ];
    for (index, layer) in layers.iter().enumerate() {
        let last = index + 1 == layers.len();
        let written = if last {
            held.changed(ImagePart::Layer, layer)
        } else {
            layer.clone()
        };
        blobs.push(blob(layer, written));
    }
    blobs.sort_by(|first, second| first.path.cmp(&second.path));
    blobs.dedup();
    blobs
}

/// The image of one platform holding the main program at `/usr/local/bin/<program>` and running
/// as the user given.
pub(crate) fn build(platform: Platform, version: &str, held: &ImageContent<'_>) -> Result<Image, FixtureError> {
    let tars = layer_tars(held)?;
    let layers = tars
        .iter()
        .map(|tar| archive::gzip(tar))
        .collect::<Result<Vec<_>, _>>()?;
    let config = configuration(platform, held, &tars)?;
    let manifest = manifest(held, &config, &layers)?;
    let mut manifest_descriptor = descriptor(MANIFEST_TYPE, &manifest);
    manifest_descriptor["annotations"] = json!({ "org.opencontainers.image.ref.name": version });
    let index = json_bytes(&json!({
        "schemaVersion": 2,
        "mediaType": INDEX_TYPE,
        "manifests": [manifest_descriptor],
    }))?;
    let mut entries = vec![
        Entry::file("oci-layout", br#"{"imageLayoutVersion":"1.0.0"}"#.to_vec(), false),
        Entry::file("index.json", index, false),
    ];
    entries.extend(blobs(held, &config, &manifest, &layers));
    Ok(Image {
        bytes: archive::tar(&entries)?,
        manifest_digest: digest(&manifest),
    })
}

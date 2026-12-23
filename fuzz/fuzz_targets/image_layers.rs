//! The tree that the layers of an image give together (DLV-3.7, DLV-3.8), on any two layers: the
//! image around them is written here with right digests, which the fuzzer cannot guess, so that
//! their content is reached. It never panics, and only what the layers hold is refused.
//!
//! The input is the length of the first layer, 4 bytes, little-endian; the first layer; and the
//! second one. Both are tar archives.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_image::read_image;
use ornis_release_files::Sha256;
use std::io::Cursor;

/// The blocks of a tar archive.
const BLOCK: usize = 512;

/// Adds a regular file to a tar archive.
fn add(archive: &mut Vec<u8>, path: &str, content: &[u8]) {
    let mut header = [0_u8; BLOCK];
    let mut put = |start: usize, text: &str| header[start..start + text.len()].copy_from_slice(text.as_bytes());
    put(0, path);
    put(100, "0000644\0");
    put(124, &format!("{:011o}\0", content.len()));
    put(136, "00000000000\0");
    put(148, "        ");
    put(156, "0");
    put(257, "ustar\0");
    put(263, "00");
    let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    archive.extend_from_slice(&header);
    archive.extend_from_slice(content);
    archive.resize(archive.len().next_multiple_of(BLOCK), 0);
}

fn digest(content: &[u8]) -> String {
    format!("sha256:{}", Sha256::of(content).to_hex())
}

fn descriptor(kind: &str, content: &[u8]) -> String {
    let (digest, size) = (digest(content), content.len());
    format!(r#"{{"mediaType":"application/vnd.oci.image.{kind}","digest":"{digest}","size":{size}}}"#)
}

/// The image of two layers and the digest of its manifest.
fn image(first: &[u8], second: &[u8]) -> (Vec<u8>, String) {
    let configuration = format!(
        r#"{{"architecture":"amd64","os":"linux","rootfs":{{"type":"layers","diff_ids":["{}","{}"]}}}}"#,
        digest(first),
        digest(second)
    );
    let manifest = format!(
        r#"{{"schemaVersion":2,"config":{},"layers":[{},{}]}}"#,
        descriptor("config.v1+json", configuration.as_bytes()),
        descriptor("layer.v1.tar", first),
        descriptor("layer.v1.tar", second)
    );
    let index = descriptor("manifest.v1+json", manifest.as_bytes());
    let index = format!(r#"{{"schemaVersion":2,"manifests":[{index}]}}"#);
    let mut archive = Vec::new();
    let mut written = std::collections::BTreeSet::new();
    add(&mut archive, "oci-layout", b"{}");
    add(&mut archive, "index.json", index.as_bytes());
    for blob in [configuration.as_bytes(), manifest.as_bytes(), first, second] {
        if written.insert(Sha256::of(blob).to_hex()) {
            add(
                &mut archive,
                &format!("blobs/sha256/{}", Sha256::of(blob).to_hex()),
                blob,
            );
        }
    }
    archive.resize(archive.len() + 2 * BLOCK, 0);
    (archive, digest(manifest.as_bytes()))
}

fuzz_target!(|data: &[u8]| {
    let Some((length, layers)) = data.split_first_chunk::<4>() else {
        return;
    };
    let length = usize::try_from(u32::from_le_bytes(*length)).unwrap_or(usize::MAX);
    let (first, second) = layers.split_at(length.min(layers.len()));
    let (archive, manifest) = image(first, second);
    let read = read_image(&mut Cursor::new(archive), &manifest, "/usr/local/bin/ceyx");
    // What is refused is a layer, never the image written here.
    assert!(!matches!(
        read,
        Err(ornis_image::ImageError::DigestMismatch
            | ornis_image::ImageError::ManifestNotFound
            | ornis_image::ImageError::BlobNotFound
            | ornis_image::ImageError::Layout
            | ornis_image::ImageError::AmbiguousKey
            | ornis_image::ImageError::Document
            | ornis_image::ImageError::Invalid)
    ));
});

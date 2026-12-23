//! The limits of an image (DLV-14.11), with the test case 10c of `spec/delivery/check.md`.
#![allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_archive::{ArchiveError, Limit};
use ornis_findings::{Code, Finding, Rule};
use ornis_image::{ImageError, read_image};
use ornis_release_files::Sha256;
use ornis_test_fixtures::{ImageDocument, ImageLayer};
use std::io::Cursor;
use support::{LINUX, assert_accepted, assert_one, block, findings_of, layer, release};

/// A layer of this many entries, each in 30 folders.
fn deep(entries: usize, layer_number: usize) -> ImageLayer {
    let folders = "d/".repeat(30);
    (0..entries).fold(layer(), |layer, index| {
        let path = format!("{folders}{layer_number}-{index}");
        if index % 2 == 0 {
            layer.with_link(&path, "x")
        } else {
            layer.with_file(&path, b"")
        }
    })
}

#[test]
fn dlv_14_11_case_10c_the_layers_of_an_image_together() {
    let refused = |layers: &[ImageLayer]| assert_one(layers, Code::ArchiveLimit, Rule::DLV_14_11);
    // The first layer holds the program.
    let small: Vec<ImageLayer> = (0..127).map(|number| deep(1, number)).collect();
    refused(&small);
    assert_accepted(&small[..126]);
    refused(&[deep(40_000, 1), deep(40_000, 2), deep(40_000, 3)]);
    // A repeated layer counts each time.
    refused(&[deep(40_000, 1), deep(40_000, 1), deep(40_000, 1)]);
}

#[test]
fn dlv_14_11_case_10c_a_document_of_4_mib_and_one_byte() {
    use ImageDocument::{Configuration, Index, Manifest};
    let longest = 4 * 1024 * 1024;
    let blanks = |count: usize| format!("{}{{", " ".repeat(count));
    for document in [Index, Manifest, Configuration] {
        let with = |count| findings_of(&release(&[]).with_image_document_text(LINUX, document, "{", &blanks(count)));
        assert_eq!(with(longest - 2000), Vec::<Finding>::new());
        let findings = with(longest);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code(), Code::ArchiveLimit);
    }
}

/// A gzip member without a content.
const EMPTY_MEMBER: [u8; 20] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// An image layout archive with one layer, given this many times, and the digest of its manifest.
fn repeated(media_type: &str, layer: &[u8], stream: &[u8], times: usize) -> (Vec<u8>, String) {
    let digest = |content: &[u8]| format!("sha256:{}", Sha256::of(content).to_hex());
    let descriptor = |kind: &str, content: &[u8]| {
        let (digest, size) = (digest(content), content.len());
        format!(r#"{{"mediaType":"application/vnd.oci.image.{kind}","digest":"{digest}","size":{size}}}"#)
    };
    let list = |one: String| vec![one; times].join(",");
    let diff_ids = list(format!("\"{}\"", digest(stream)));
    let rootfs = format!(r#"{{"type":"layers","diff_ids":[{diff_ids}]}}"#);
    let configuration = format!(r#"{{"architecture":"amd64","os":"linux","rootfs":{rootfs}}}"#);
    let layers = list(descriptor(media_type, layer));
    let config = descriptor("config.v1+json", configuration.as_bytes());
    let manifest = format!(r#"{{"schemaVersion":2,"config":{config},"layers":[{layers}]}}"#);
    let manifest_descriptor = descriptor("manifest.v1+json", manifest.as_bytes());
    let index = format!(r#"{{"schemaVersion":2,"manifests":[{manifest_descriptor}]}}"#);
    let mut archive = Vec::new();
    let mut add = |path: &str, content: &[u8]| {
        archive.extend_from_slice(&block(b'0', path, content.len() as u64, |_| {}));
        archive.extend_from_slice(content);
        archive.resize(archive.len().next_multiple_of(512), 0);
    };
    add("oci-layout", b"{}");
    add("index.json", index.as_bytes());
    for blob in [configuration.as_bytes(), manifest.as_bytes(), layer] {
        add(&format!("blobs/sha256/{}", Sha256::of(blob).to_hex()), blob);
    }
    archive.resize(archive.len() + 1024, 0);
    (archive, digest(manifest.as_bytes()))
}

#[test]
fn dlv_14_11_case_10c_the_compressed_bytes_of_a_repeated_layer() {
    // An empty member of gzip, over and over: 34 MiB that are nothing once decompressed.
    let members = EMPTY_MEMBER.repeat(34 * 1024 * 1024 / EMPTY_MEMBER.len());
    let (image, manifest) = repeated("layer.v1.tar+gzip", &members, b"", 127);
    let read = read_image(&mut Cursor::new(image), &manifest, "/usr/local/bin/accipiter");
    assert!(
        matches!(read, Err(ImageError::Archive(ArchiveError::Limit(Limit::TotalSize)))),
        "{read:?}"
    );
}

/// The checksum of gzip.
fn checksum(content: &[u8]) -> u32 {
    let bit = |sum: u32, _| sum >> 1 ^ (0xedb8_8320 * (sum & 1));
    let sum = content
        .iter()
        .fold(u32::MAX, |sum, byte| (0..8).fold(sum ^ u32::from(*byte), bit));
    !sum
}

/// A layer of one folder in this many gzip members, the last ones empty, and its stream.
fn in_members(count: usize) -> (Vec<u8>, Vec<u8>) {
    let stream = [block(b'5', "usr", 0, |_| {}), vec![0; 1024]].concat();
    let mut member = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let length = stream.len() as u16;
    // One stored block.
    member.push(1);
    member.extend(length.to_le_bytes());
    member.extend((!length).to_le_bytes());
    member.extend_from_slice(&stream);
    member.extend(checksum(&stream).to_le_bytes());
    member.extend(u32::from(length).to_le_bytes());
    member.extend(EMPTY_MEMBER.repeat(count - 1));
    (member, stream)
}

/// Reads the image of a layer in this many gzip members, given this many times.
fn read_members(count: usize, times: usize) -> Result<(), ImageError> {
    let (layer, stream) = in_members(count);
    let (image, manifest) = repeated("layer.v1.tar+gzip", &layer, &stream, times);
    read_image(&mut Cursor::new(image), &manifest, "/x").map(|_| ())
}

#[test]
fn dlv_14_11_case_10c_the_gzip_members_of_the_layers_together() {
    for (count, times) in [(100_000, 1), (787, 127)] {
        let read = read_members(count, times);
        assert!(read.is_ok(), "{count} {times}: {read:?}");
    }
    for (count, times) in [(100_001, 1), (788, 127)] {
        let read = read_members(count, times);
        let is_refused = matches!(read, Err(ImageError::Archive(ArchiveError::Limit(Limit::GzipMembers))));
        assert!(is_refused, "{count} {times}: {read:?}");
    }
}

#[test]
fn dlv_14_11_a_repeated_layer_is_read_each_time_and_verified_once() {
    let layer = [block(b'5', "usr", 0, |_| {}), vec![0; 1024]].concat();
    let (image, manifest) = repeated("layer.v1.tar", &layer, &layer, 127);
    assert!(read_image(&mut Cursor::new(image), &manifest, "/x").is_ok());
    let (image, manifest) = repeated("layer.v1.tar", &layer, b"another stream", 2);
    let read = read_image(&mut Cursor::new(image), &manifest, "/x");
    assert!(matches!(read, Err(ImageError::DigestMismatch)), "{read:?}");
}

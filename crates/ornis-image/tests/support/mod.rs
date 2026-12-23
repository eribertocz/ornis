//! What the tests of the layers of an image share: an image with the right program in its first
//! layer, and its findings.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test helper: a failed expectation is a failed test; each test file uses part of it"
)]

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_image::image_findings;
use ornis_release_files::Sha256;
use ornis_release_sheet::{FileRole, ImageDetails, SheetReader};
use ornis_test_fixtures::{ImageLayer, Platform, Release};
use std::io::Cursor;

pub const LINUX: Platform = Platform::LinuxX64;
pub const IMAGE: &str = "accipiter-0.9.0-linux-x86-64.oci.tar";
pub const PROGRAM: &str = "usr/local/bin/accipiter";
/// The content of the right program, in the first layer and in the archive.
pub const RIGHT: &[u8] = b"the right program\n";

pub fn layer() -> ImageLayer {
    ImageLayer::new()
}

/// A release whose image has the right program in its first layer and these layers above.
pub fn release(layers: &[ImageLayer]) -> Release {
    let release = Release::service().with_image(LINUX).with_image_program(LINUX, RIGHT);
    layers
        .iter()
        .fold(release, |release, layer| release.with_image_layer(LINUX, layer.clone()))
}

pub fn findings(layers: &[ImageLayer]) -> Vec<Finding> {
    findings_of(&release(layers))
}

/// The findings of the image of a release.
pub fn findings_of(release: &Release) -> Vec<Finding> {
    let files = release.build().expect("a fixture release");
    let reader = SheetReader::new().expect("the embedded schema compiles");
    let sheet = reader
        .read(files.get(&files.sheet_name()).expect("the sheet"))
        .expect("a valid sheet");
    let details: &ImageDetails = sheet
        .files()
        .iter()
        .find_map(|entry| match &entry.role {
            FileRole::Image(details) => Some(details),
            FileRole::Archive | FileRole::BillOfMaterials => None,
        })
        .expect("the entry of the image");
    let mut image = Cursor::new(files.get(IMAGE).expect("the image").to_vec());
    let name = ReleaseFileName::new(IMAGE).expect("a name");
    image_findings(&name, &mut image, details, Some(Sha256::of(RIGHT))).expect("a readable image")
}

pub fn assert_accepted(layers: &[ImageLayer]) {
    assert_eq!(findings(layers), Vec::new(), "{layers:?}");
}

pub fn assert_one(layers: &[ImageLayer], code: Code, rule: Rule) {
    let expected = Finding::new(code, rule, ReleaseFileName::new(IMAGE).expect("a name"));
    assert_eq!(findings(layers), [expected], "{layers:?}");
}

pub fn assert_mismatch(layers: &[ImageLayer]) {
    assert_one(layers, Code::ImageMismatch, Rule::DLV_2_5);
}

pub fn assert_release_mismatch(release: &Release, what: &str) {
    let name = ReleaseFileName::new(IMAGE).expect("a name");
    let expected = Finding::new(Code::ImageMismatch, Rule::DLV_2_5, name);
    assert_eq!(findings_of(release), [expected], "{what}");
}

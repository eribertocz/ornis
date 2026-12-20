//! The container image of a release (DLV-2.5), with the test cases 8 and 9 of
//! `spec/delivery/check.md`. The images are those of `ornis-test-fixtures`.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_image::{ImageError, archive_program_digest, image_findings, missing_image_findings, read_image};
use ornis_release_files::{Classified, NamedFile, Sha256, classify};
use ornis_release_sheet::{FileRole, ImageDetails, ReleaseSheet, SheetReader};
use ornis_test_fixtures::{Platform, Release, ReleaseFiles};
use serde_json::json;
use std::io::Cursor;

const LINUX: Platform = Platform::LinuxX64;

fn build(release: Release) -> ReleaseFiles {
    release.build().expect("a fixture release")
}

fn sheet(files: &ReleaseFiles) -> ReleaseSheet {
    let reader = SheetReader::new().expect("the embedded schema compiles");
    reader
        .read(files.get(&files.sheet_name()).expect("the sheet"))
        .expect("a valid sheet")
}

fn details(sheet: &ReleaseSheet, name: &str) -> ImageDetails {
    let entry = sheet
        .files()
        .iter()
        .find(|entry| entry.name.as_str() == name)
        .expect("the entry of the image");
    match &entry.role {
        FileRole::Image(details) => details.clone(),
        other => panic!("not an image: {other:?}"),
    }
}

fn archive_program(files: &ReleaseFiles, program: &str) -> Option<Sha256> {
    let archive = files.get(&files.archive_name(LINUX)).expect("the archive");
    archive_program_digest(archive, program).expect("a readable archive")
}

/// The findings of the Linux image of a fixture release against its archive and its sheet.
fn findings(release: Release) -> Vec<Finding> {
    let files = build(release.with_image(LINUX));
    let name = files.image_name(LINUX);
    let image = files.get(&name).expect("the image").to_vec();
    let details = details(&sheet(&files), &name);
    let file = ReleaseFileName::new(name).expect("a name");
    image_findings(
        &file,
        &mut Cursor::new(image),
        &details,
        archive_program(&files, "accipiter"),
    )
    .expect("a readable image")
}

fn assert_mismatch(findings: &[Finding]) {
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = findings.first().expect("one finding");
    assert_eq!(finding.code(), Code::ImageMismatch);
    assert_eq!(finding.rule(), Rule::DLV_2_5);
    assert_eq!(finding.file(), "accipiter-0.9.0-linux-x86-64.oci.tar");
}

fn named(files: &ReleaseFiles) -> Vec<NamedFile> {
    let classified = files.names().into_iter().map(classify);
    classified
        .filter_map(|result| match result {
            Ok(Classified::Release(file)) => Some(file),
            _ => None,
        })
        .collect()
}

fn missing(release: Release) -> Vec<String> {
    let files = build(release);
    let findings = missing_image_findings(&sheet(&files), &named(&files));
    findings
        .iter()
        .inspect(|finding| {
            assert_eq!(finding.code(), Code::MissingImage);
            assert_eq!(finding.rule(), Rule::DLV_2_5);
        })
        .map(|finding| finding.file().to_owned())
        .collect()
}

#[test]
fn dlv_2_5_the_image_of_a_fixture_release_holds_the_program_of_its_archive() {
    assert_eq!(findings(Release::service()), Vec::new());
}

#[test]
fn dlv_2_5_the_image_gives_its_user_and_its_program() {
    let files = build(Release::service().with_image(LINUX));
    let name = files.image_name(LINUX);
    let details = details(&sheet(&files), &name);
    let mut image = Cursor::new(files.get(&name).expect("the image").to_vec());
    let contents =
        read_image(&mut image, details.digest.as_str(), details.program_path.as_str()).expect("a readable image");
    assert_eq!(contents.user.as_deref(), Some("65532:65532"));
    assert_eq!(contents.program, archive_program(&files, "accipiter"));
    assert!(contents.program.is_some());
}

#[test]
fn dlv_2_5_case_9_an_image_whose_program_has_another_sha_256_is_a_mismatch() {
    let release = Release::service().with_image_program(LINUX, b"another program\n");
    assert_mismatch(&findings(release));
}

#[test]
fn dlv_2_5_an_image_that_runs_as_root_is_a_mismatch() {
    for root in ["0:0", "0", "root", "root:root", ""] {
        assert_mismatch(&findings(Release::service().with_image_user(LINUX, root)));
    }
}

#[test]
fn dlv_2_5_an_image_that_runs_as_another_user_is_a_mismatch() {
    assert_mismatch(&findings(Release::service().with_image_user(LINUX, "1000:1000")));
}

#[test]
fn dlv_2_5_an_image_without_the_program_at_its_path_is_a_mismatch() {
    let files = build(Release::service().with_image(LINUX));
    let name = files.image_name(LINUX);
    let mut details = details(&sheet(&files), &name);
    let other = json!("/usr/local/bin/accipiter-other");
    details.program_path = serde_json::from_value(other).expect("a program path");
    let file = ReleaseFileName::new(name.clone()).expect("a name");
    let mut image = Cursor::new(files.get(&name).expect("the image").to_vec());
    let found = image_findings(&file, &mut image, &details, archive_program(&files, "accipiter"));
    assert_mismatch(&found.expect("a readable image"));
}

#[test]
fn dlv_2_5_a_manifest_digest_absent_from_the_index_is_not_read() {
    let files = build(Release::service().with_image(LINUX));
    let name = files.image_name(LINUX);
    let mut image = Cursor::new(files.get(&name).expect("the image").to_vec());
    let digest = format!("sha256:{}", "0".repeat(64));
    let result = read_image(&mut image, &digest, "/usr/local/bin/accipiter");
    assert!(matches!(result, Err(ImageError::ManifestNotFound)), "{result:?}");
    let result = read_image(&mut Cursor::new(b"not an image".to_vec()), &digest, "/x");
    assert!(
        matches!(result, Err(ImageError::Archive(_) | ImageError::Invalid)),
        "{result:?}"
    );
}

#[test]
fn dlv_2_5_case_8_a_service_without_a_linux_x86_64_image_is_missing_one() {
    assert_eq!(missing(Release::service()), ["accipiter-0.9.0-linux-x86-64.oci.tar"]);
    assert_eq!(missing(Release::service().with_image(LINUX)), Vec::<String>::new());
}

#[test]
fn dlv_2_5_a_linux_arm64_archive_needs_its_image() {
    let release = Release::service().with_platform(Platform::LinuxArm64).with_image(LINUX);
    assert_eq!(missing(release), ["accipiter-0.9.0-linux-arm64.oci.tar"]);
    let both = Release::service()
        .with_platform(Platform::LinuxArm64)
        .with_image(LINUX)
        .with_image(Platform::LinuxArm64);
    assert_eq!(missing(both), Vec::<String>::new());
}

#[test]
fn dlv_2_5_a_tool_needs_an_image_only_with_commands_serve() {
    assert_eq!(missing(Release::tool()), Vec::<String>::new());
    let serving = Release::tool().with_sheet_value("/commands/serve", json!(["serve"]));
    assert_eq!(missing(serving), ["menura-1.7.0-linux-x86-64.oci.tar"]);
}

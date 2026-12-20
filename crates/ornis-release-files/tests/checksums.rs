//! The checksums file of DLV-4.1: its format, the files it lists and the SHA-256 of each, with
//! the test cases 8 and 9 of `spec/delivery/contract.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_release_files::{ChecksumsFile, Sha256, check_checksums};
use ornis_test_fixtures::{Platform, Release, ReleaseFiles};
use std::collections::BTreeMap;

fn digests(files: &ReleaseFiles) -> BTreeMap<String, Sha256> {
    files
        .iter()
        .map(|(name, content)| (name.to_owned(), Sha256::of(content)))
        .collect()
}

fn check(release: Release) -> Vec<Finding> {
    let files = release.build().expect("a fixture release");
    let content = files.get(&files.checksums_name()).expect("the checksums file");
    let name = ReleaseFileName::new(files.checksums_name()).expect("a non-empty name");
    check_checksums(&name, content, &digests(&files))
}

fn codes(findings: &[Finding]) -> Vec<(Code, Rule, String)> {
    findings
        .iter()
        .map(|finding| (finding.code(), finding.rule(), finding.file().to_owned()))
        .collect()
}

fn format_finding() -> Vec<(Code, Rule, String)> {
    vec![(
        Code::ChecksumsFormat,
        Rule::DLV_4_1,
        "menura-1.7.0-sha256sums.txt".to_owned(),
    )]
}

#[test]
fn dlv_4_1_the_checksums_of_a_fixture_release_pass() {
    assert_eq!(check(Release::tool()), []);
    assert_eq!(check(Release::service().with_image(Platform::LinuxX64)), []);
}

#[test]
fn dlv_4_1_the_format_of_sha256sum_is_read() {
    let digest = "a".repeat(64);
    let text = format!("{digest}  a.txt\n{digest}  b.txt\n");
    let file = ChecksumsFile::parse(text.as_bytes()).expect("the format of DLV-4.1");
    let names: Vec<&str> = file.lines().iter().map(|line| line.name()).collect();
    assert_eq!(names, ["a.txt", "b.txt"]);
    assert_eq!(file.digest_of("b.txt").map(|digest| digest.to_hex()), Some(digest));
    assert_eq!(file.digest_of("c.txt"), None);
}

#[test]
fn dlv_4_1_every_break_of_the_format_is_refused() {
    let digest = "a".repeat(64);
    let cases = [
        format!("{digest}  a.txt"),
        format!("{digest}  a.txt\r\n"),
        format!("{digest} a.txt\n"),
        format!("{digest}   \n"),
        format!("{digest}  \n"),
        format!("{}  a.txt\n", "a".repeat(63)),
        format!("{}  a.txt\n", "g".repeat(64)),
        format!("{digest}  b.txt\n{digest}  a.txt\n"),
        format!("{digest}  a.txt\n{digest}  a.txt\n"),
        format!("{digest}  a.txt\n\n"),
    ];
    for case in cases {
        assert!(ChecksumsFile::parse(case.as_bytes()).is_err(), "{case:?}");
    }
    assert!(ChecksumsFile::parse(&[0xff, b'\n']).is_err());
}

#[test]
fn dlv_4_1_names_are_sorted_by_byte() {
    let digest = "a".repeat(64);
    let text = format!("{digest}  B.txt\n{digest}  a.txt\n");
    assert!(ChecksumsFile::parse(text.as_bytes()).is_ok());
}

#[test]
fn dlv_4_1_case_8_upper_case_digits() {
    assert_eq!(
        codes(&check(Release::tool().with_checksums_upper_case())),
        format_finding()
    );
}

#[test]
fn dlv_4_1_case_8_unsorted_lines() {
    assert_eq!(
        codes(&check(Release::tool().with_checksums_unsorted())),
        format_finding()
    );
}

#[test]
fn dlv_4_1_case_9_an_archive_whose_sha256_differs_names_the_file() {
    let name = "menura-1.7.0-linux-x86-64.tar.gz";
    assert_eq!(
        codes(&check(Release::tool().with_wrong_checksum(name))),
        [(Code::ChecksumMismatch, Rule::DLV_4_1, name.to_owned())]
    );
}

#[test]
fn dlv_4_1_a_release_file_missing_from_the_checksums() {
    let release = Release::tool().without_checksums_line("menura-1.7.0-release.json");
    assert_eq!(codes(&check(release)), format_finding());
}

#[test]
fn dlv_4_1_the_checksums_file_and_signatures_are_not_listed() {
    let itself = Release::tool().with_checksums_line("menura-1.7.0-sha256sums.txt");
    assert_eq!(codes(&check(itself)), format_finding());
    let signature = Release::tool()
        .with_attached_file("menura-1.7.0-release.json.sigstore.json", b"{}")
        .with_attached_file_in_checksums("menura-1.7.0-release.json.sigstore.json");
    assert_eq!(codes(&check(signature)), format_finding());
}

#[test]
fn dlv_4_1_an_unknown_release_file_name_is_refused() {
    let release = Release::tool().with_checksums_line("menura-1.7.0-linux-arm64.tar.gz");
    assert_eq!(codes(&check(release)), format_finding());
}

#[test]
fn dlv_4_1_an_extra_attached_file_with_a_right_hash() {
    let release = Release::tool()
        .with_attached_file("menura-1.7.0-openapi.yaml", b"openapi: 3.1.0\n")
        .with_attached_file_in_checksums("menura-1.7.0-openapi.yaml");
    assert_eq!(check(release), []);
}

#[test]
fn dlv_4_1_an_extra_attached_file_with_a_wrong_hash() {
    let name = "menura-1.7.0-openapi.yaml";
    let release = Release::tool()
        .with_attached_file(name, b"openapi: 3.1.0\n")
        .with_attached_file_in_checksums(name)
        .with_wrong_checksum(name);
    assert_eq!(
        codes(&check(release)),
        [(Code::ChecksumMismatch, Rule::DLV_4_1, name.to_owned())]
    );
}

#[test]
fn dlv_4_1_an_attached_file_listed_but_absent_is_not_verified() {
    let release = Release::tool().with_checksums_line("menura-1.7.0-openapi.yaml");
    assert_eq!(check(release), []);
}

#[test]
fn dlv_4_1_an_attached_file_need_not_be_listed() {
    let release = Release::tool().with_attached_file("menura-1.7.0-openapi.yaml", b"openapi: 3.1.0\n");
    assert_eq!(check(release), []);
}

#[test]
fn dlv_4_1_the_sha256_of_a_reader_is_that_of_its_bytes() {
    let data = b"invented content";
    assert_eq!(
        Sha256::of_reader(&data[..]).expect("a readable slice"),
        Sha256::of(data)
    );
    assert_eq!(
        Sha256::of(b"").to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

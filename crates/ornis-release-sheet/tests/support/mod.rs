//! What the tests of the sheet share: a reader, fixture sheets and the findings as plain values.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test file: a failed expectation is a failed test; each test uses part of this module"
)]

use ornis_findings::Code;
use ornis_release_sheet::{ReleaseSheet, SheetFinding, SheetReader};
use ornis_test_fixtures::Release;

pub fn sheet_bytes(release: Release) -> Vec<u8> {
    let files = release.build().expect("a fixture release");
    files.get(&files.sheet_name()).expect("the sheet").to_vec()
}

pub fn read_bytes(bytes: &[u8]) -> Result<ReleaseSheet, Vec<SheetFinding>> {
    SheetReader::new().expect("the embedded schema compiles").read(bytes)
}

pub fn read(release: Release) -> Result<ReleaseSheet, Vec<SheetFinding>> {
    read_bytes(&sheet_bytes(release))
}

/// The findings of a sheet as (code, rule, location).
pub fn findings(release: Release) -> Vec<(Code, &'static str, String)> {
    plain(read(release).expect_err("an invalid sheet"))
}

pub fn plain(findings: Vec<SheetFinding>) -> Vec<(Code, &'static str, String)> {
    findings
        .iter()
        .map(|finding| {
            (
                finding.code(),
                finding.rule().as_str(),
                finding.location().as_str().to_owned(),
            )
        })
        .collect()
}

pub fn invalid(rule: &'static str, location: &str) -> (Code, &'static str, String) {
    (Code::SheetInvalid, rule, location.to_owned())
}

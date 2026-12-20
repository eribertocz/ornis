//! The bill of materials of each archive (DLV-4.5), with the test cases 14 and 15 of
//! `spec/delivery/contract.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_bom::{BillError, bill_findings, missing_bill_findings, read_bill};
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_release_files::{Classified, NamedFile, ProgramName, classify};
use ornis_test_fixtures::{Platform, Release, ReleaseFiles};
use serde_json::{Value, json};

const PLATFORM: Platform = Platform::LinuxX64;

fn build(release: Release) -> ReleaseFiles {
    release.build().expect("a fixture release")
}

fn programs(files: &ReleaseFiles) -> Vec<ProgramName> {
    let sheet: Value = serde_json::from_slice(files.get(&files.sheet_name()).expect("the sheet")).expect("JSON");
    let list = sheet["programs"].as_array().expect("programs").iter();
    list.map(|program| ProgramName::parse(program["name"].as_str().expect("a name")).expect("a program"))
        .collect()
}

fn findings_of(files: &ReleaseFiles, bytes: &[u8]) -> Vec<Finding> {
    let name = ReleaseFileName::new(files.bill_name(PLATFORM)).expect("a name");
    bill_findings(&name, bytes, &programs(files))
}

fn fixture_bill(files: &ReleaseFiles) -> Value {
    serde_json::from_slice(files.get(&files.bill_name(PLATFORM)).expect("the bill")).expect("JSON")
}

/// The findings of the bill of a tool release after a change of its JSON.
fn findings_after(change: impl FnOnce(&mut Value)) -> Vec<Finding> {
    let files = build(Release::tool());
    let mut bill = fixture_bill(&files);
    change(&mut bill);
    findings_of(&files, &serde_json::to_vec(&bill).expect("JSON"))
}

fn locations(findings: &[Finding]) -> Vec<Option<String>> {
    findings
        .iter()
        .inspect(|finding| {
            assert_eq!(finding.code(), Code::BomInvalid);
            assert_eq!(finding.rule(), Rule::DLV_4_5);
        })
        .map(|finding| finding.location().map(|pointer| pointer.as_str().to_owned()))
        .collect()
}

fn last_component(bill: &mut Value) -> &mut Value {
    bill["components"]
        .as_array_mut()
        .and_then(|list| list.last_mut())
        .expect("a component")
}

#[test]
fn dlv_4_5_the_bills_of_a_fixture_release_meet_dlv_4_5() {
    for release in [Release::tool(), Release::service()] {
        let files = build(release);
        for platform in Platform::REQUIRED {
            let name = ReleaseFileName::new(files.bill_name(platform)).expect("a name");
            let bytes = files.get(name.as_str()).expect("the bill");
            assert_eq!(bill_findings(&name, bytes, &programs(&files)), Vec::new());
        }
    }
}

#[test]
fn dlv_4_5_case_14_a_bill_in_cyclonedx_1_4_is_invalid() {
    let files = build(Release::tool().with_bill_spec_version(PLATFORM, "1.4"));
    let bytes = files.get(&files.bill_name(PLATFORM)).expect("the bill");
    assert_eq!(read_bill(bytes).err(), Some(BillError::SpecVersion));
    let findings = findings_of(&files, bytes);
    assert_eq!(locations(&findings), [None]);
    assert_eq!(
        findings.first().map(Finding::file),
        Some(files.bill_name(PLATFORM).as_str())
    );
}

#[test]
fn dlv_4_5_cyclonedx_1_6_and_1_7_are_read() {
    for version in ["1.6", "1.7"] {
        assert_eq!(findings_after(|bill| bill["specVersion"] = json!(version)), Vec::new());
    }
}

#[test]
fn dlv_4_5_an_unknown_cyclonedx_version_is_invalid() {
    assert_eq!(
        locations(&findings_after(|bill| bill["specVersion"] = json!("2.0"))),
        [None]
    );
}

#[test]
fn dlv_4_5_case_15_a_component_without_a_license_is_named_by_its_place() {
    let files = build(Release::tool().with_bill_component_without_license(PLATFORM));
    let bytes = files.get(&files.bill_name(PLATFORM)).expect("the bill");
    let last = fixture_bill(&files)["components"].as_array().expect("components").len() - 1;
    assert_eq!(
        locations(&findings_of(&files, bytes)),
        [Some(format!("/components/{last}"))]
    );
}

#[test]
fn dlv_4_5_case_18_a_component_with_only_license_name_is_named_by_its_place() {
    let files = build(Release::tool());
    let last = fixture_bill(&files)["components"].as_array().expect("components").len() - 1;
    let findings = findings_after(|bill| {
        last_component(bill)["licenses"] = json!([{ "license": { "name": "Invented Licence" } }]);
    });
    assert_eq!(locations(&findings), [Some(format!("/components/{last}"))]);
}

#[test]
fn dlv_4_5_a_component_without_its_version_or_its_name_is_invalid() {
    let without_version = findings_after(|bill| {
        last_component(bill)
            .as_object_mut()
            .expect("an object")
            .remove("version");
    });
    assert_eq!(locations(&without_version).len(), 1);
    let blank_name = findings_after(|bill| last_component(bill)["name"] = json!(" "));
    assert_eq!(locations(&blank_name).len(), 1);
}

#[test]
fn dlv_4_5_a_license_is_an_spdx_expression_parsed_not_matched() {
    for accepted in [
        json!([{ "expression": "MIT OR Apache-2.0" }]),
        json!([{ "expression": "(MIT AND BSD-3-Clause) OR LicenseRef-invented" }]),
        json!([{ "license": { "id": "Apache-2.0" } }]),
    ] {
        let findings = findings_after(|bill| last_component(bill)["licenses"] = accepted.clone());
        assert_eq!(findings, Vec::new(), "{accepted}");
    }
    for refused in [
        json!([{ "expression": "MIT/Apache-2.0" }]),
        json!([{ "expression": "MIT OR" }]),
        json!([{ "expression": "Invented-Licence-1.0" }]),
        json!([{ "license": { "name": "MIT" } }]),
        json!([]),
    ] {
        let findings = findings_after(|bill| last_component(bill)["licenses"] = refused.clone());
        assert_eq!(locations(&findings).len(), 1, "{refused}");
    }
}

#[test]
fn dlv_4_5_a_nested_component_is_checked_at_its_place() {
    let findings = findings_after(|bill| {
        let nested = json!([{ "type": "library", "name": "inner", "version": "1.0.0" }]);
        last_component(bill)["components"] = nested;
    });
    let files = build(Release::tool());
    let last = fixture_bill(&files)["components"].as_array().expect("components").len() - 1;
    assert_eq!(locations(&findings), [Some(format!("/components/{last}/components/0"))]);
}

#[test]
fn dlv_4_5_a_program_of_the_archive_not_described_is_invalid() {
    let findings = findings_after(|bill| {
        bill["components"].as_array_mut().expect("components").remove(0);
    });
    assert_eq!(locations(&findings), [None]);
}

#[test]
fn dlv_4_5_a_file_that_is_not_a_cyclonedx_document_is_invalid() {
    let files = build(Release::tool());
    for bytes in [&b"not JSON"[..], br#"{"bomFormat":"SPDX","specVersion":"1.5"}"#] {
        assert_eq!(read_bill(bytes).err(), Some(BillError::NotCycloneDx));
        assert_eq!(locations(&findings_of(&files, bytes)), [None]);
    }
}

fn named(files: &ReleaseFiles) -> Vec<NamedFile> {
    files
        .names()
        .into_iter()
        .filter_map(|name| match classify(name) {
            Ok(Classified::Release(file)) => Some(file),
            _ => None,
        })
        .collect()
}

#[test]
fn dlv_4_5_an_archive_without_its_bill_is_bom_missing() {
    let complete = build(Release::service());
    assert_eq!(missing_bill_findings(&named(&complete)), Vec::new());
    let bill = complete.bill_name(Platform::WindowsX64);
    let files = build(Release::service().without_file(&bill));
    let findings = missing_bill_findings(&named(&files));
    assert_eq!(findings.len(), 1);
    let finding = findings.first().expect("one finding");
    assert_eq!(finding.code(), Code::BomMissing);
    assert_eq!(finding.rule(), Rule::DLV_4_5);
    assert_eq!(finding.file(), bill);
}

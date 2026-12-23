//! When the releases of a row fit together (CMP-2), with the test cases 1 to 3 and 2b of
//! `spec/platform/compatibility-table.md`. The sheets are made from the published example.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_compatibility::{CompatibilityCode, FitFinding, ModuleName, fit_findings};
use ornis_findings::Module;
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use serde_json::{Value, json};

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service.json");

/// The sheet of a release of a module, made from the published example, with these `accepts`
/// and `provides`.
fn sheet(module: &str, version: &str, accepts: Value, provides: Value) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(SERVICE).expect("the example is JSON");
    sheet["module"] = json!(module);
    sheet["version"] = json!(version);
    sheet["source"]["tag"] = json!(format!("v{version}"));
    sheet["source"]["repository"] = json!(format!("https://github.com/example-owner/{module}"));
    sheet["programs"] = json!([{"name": module, "role": "main"}]);
    sheet["accepts"] = accepts;
    sheet["provides"] = provides;
    let reader = SheetReader::new().expect("the schema compiles");
    reader.read(sheet.to_string().as_bytes()).expect("the sheet is valid")
}

fn finding(
    code: CompatibilityCode,
    release: Module,
    accepted: Module,
    contract: Option<&str>,
) -> (CompatibilityCode, Module, Module, Option<String>) {
    (code, release, accepted, contract.map(str::to_owned))
}

fn parts(findings: &[FitFinding]) -> Vec<(CompatibilityCode, Module, Module, Option<String>)> {
    findings
        .iter()
        .map(|finding| {
            let ModuleName(release) = finding.release;
            let ModuleName(accepted) = finding.accepted;
            let contract = finding.contract.as_ref().map(|name| name.as_str().to_owned());
            (finding.code, release, accepted, contract)
        })
        .collect()
}

#[test]
fn cmp_2_1_test_case_1_a_release_outside_the_accepted_range_does_not_fit() {
    let ceyx = sheet(
        "ceyx",
        "0.4.0",
        json!([{"module": "accipiter", "versions": ">=0.5.0, <0.6.0", "contracts": []}]),
        json!([]),
    );
    let accipiter = sheet("accipiter", "0.6.0", json!([]), json!([]));
    let findings = fit_findings(&[&ceyx, &accipiter]);
    assert_eq!(
        parts(&findings),
        [finding(
            CompatibilityCode::NotFitting,
            Module::Ceyx,
            Module::Accipiter,
            None
        )]
    );
    assert_eq!(findings[0].code.as_str(), "ORN_CMP_NOT_FITTING");
}

#[test]
fn cmp_2_1_releases_inside_every_range_fit() {
    let accipiter = sheet(
        "accipiter",
        "0.6.0",
        json!([{"module": "mergus", "versions": ">=0.9.0, <0.11.0", "contracts": [{"name": "manifest", "versions": ">=1.0.0, <2.0.0"}]}]),
        json!([]),
    );
    let mergus = sheet(
        "mergus",
        "0.10.2",
        json!([]),
        json!([{"name": "manifest", "version": "1.4.0"}]),
    );
    assert!(fit_findings(&[&accipiter, &mergus]).is_empty());
}

#[test]
fn cmp_2_1_a_provided_contract_outside_the_accepted_range_does_not_fit() {
    let accipiter = sheet(
        "accipiter",
        "0.6.0",
        json!([{"module": "mergus", "versions": ">=0.9.0", "contracts": [{"name": "manifest", "versions": ">=1.0.0, <2.0.0"}]}]),
        json!([]),
    );
    let mergus = sheet(
        "mergus",
        "0.9.0",
        json!([]),
        json!([{"name": "manifest", "version": "2.0.0"}]),
    );
    assert_eq!(
        parts(&fit_findings(&[&accipiter, &mergus])),
        [finding(
            CompatibilityCode::NotFitting,
            Module::Accipiter,
            Module::Mergus,
            Some("manifest")
        )]
    );
}

#[test]
fn cmp_2_1_a_pre_release_is_inside_no_range() {
    let ceyx = sheet(
        "ceyx",
        "0.4.0",
        json!([{"module": "accipiter", "versions": ">=0.5.0", "contracts": []}]),
        json!([]),
    );
    let accipiter = sheet("accipiter", "0.6.0-rc.1", json!([]), json!([]));
    assert_eq!(
        parts(&fit_findings(&[&ceyx, &accipiter])),
        [finding(
            CompatibilityCode::NotFitting,
            Module::Ceyx,
            Module::Accipiter,
            None
        )]
    );
}

#[test]
fn cmp_2_2_test_case_3_a_module_the_row_does_not_include_is_not_checked() {
    let ceyx = sheet(
        "ceyx",
        "0.4.0",
        json!([{"module": "nucifraga", "versions": ">=0.1.0, <0.2.0", "contracts": [{"name": "feed", "versions": ">=1.0.0"}]}]),
        json!([]),
    );
    let accipiter = sheet("accipiter", "0.6.0", json!([]), json!([]));
    assert!(fit_findings(&[&ceyx, &accipiter]).is_empty());
}

#[test]
fn cmp_2_3_test_case_2_an_accepted_contract_not_provided_is_absent() {
    let accipiter = sheet(
        "accipiter",
        "0.6.0",
        json!([{"module": "mergus", "versions": ">=0.9.0, <0.11.0", "contracts": [{"name": "manifest", "versions": ">=1.0.0, <2.0.0"}]}]),
        json!([]),
    );
    let mergus = sheet(
        "mergus",
        "0.9.0",
        json!([]),
        json!([{"name": "catalog", "version": "1.0.0"}]),
    );
    let findings = fit_findings(&[&accipiter, &mergus]);
    assert_eq!(
        parts(&findings),
        [finding(
            CompatibilityCode::ContractAbsent,
            Module::Accipiter,
            Module::Mergus,
            Some("manifest")
        )]
    );
    assert_eq!(findings[0].code.as_str(), "ORN_CMP_CONTRACT_ABSENT");
}

/// The sheet of 1.1 of Accipiter, which reads this place of Mergus.
fn reading(place: &str) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(SERVICE).expect("the example is JSON");
    sheet["delivery_contract"] = json!("1.1");
    sheet["accepts"] = json!([]);
    sheet["configuration"]["bindings"]["peer_places"] =
        json!([{"module": "mergus", "place": place, "key": "mergus.catalog_url"}]);
    let reader = SheetReader::new().expect("the schema compiles");
    reader.read(sheet.to_string().as_bytes()).expect("the sheet is valid")
}

#[test]
fn cmp_2_4_test_case_2b_a_place_that_its_owner_does_not_list_is_absent() {
    let mergus = sheet("mergus", "0.9.0", json!([]), json!([]));
    let findings = fit_findings(&[&reading("published"), &mergus]);
    assert_eq!(
        parts(&findings),
        [finding(
            CompatibilityCode::PlaceAbsent,
            Module::Accipiter,
            Module::Mergus,
            None
        )]
    );
    assert_eq!(findings[0].code.as_str(), "ORN_CMP_PLACE_ABSENT");
    assert_eq!(
        findings[0].place.as_ref().map(|place| place.as_str()),
        Some("published")
    );
}

#[test]
fn cmp_2_4_a_place_is_read_only_when_it_is_durable() {
    let mergus = sheet("mergus", "0.9.0", json!([]), json!([]));
    assert!(fit_findings(&[&reading("durable"), &mergus]).is_empty());
    let findings = fit_findings(&[&mergus, &reading("work")]);
    assert_eq!(findings.len(), 1, "a temporary place");
    assert_eq!(findings[0].code, CompatibilityCode::PlaceAbsent);
}

#[test]
fn cmp_2_4_a_place_of_a_module_out_of_the_row_is_not_checked() {
    let ceyx = sheet("ceyx", "0.4.0", json!([]), json!([]));
    assert!(fit_findings(&[&reading("published"), &ceyx]).is_empty());
}

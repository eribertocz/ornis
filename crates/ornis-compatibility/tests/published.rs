//! Every row of the table against the sheets that its modules published (CMP-2.5), with the case 16 of
//! `spec/platform/compatibility-table.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_compatibility::{Table, published_findings};
use ornis_findings::Module;
use ornis_release_files::Sha256;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service.json");
const VERSION: &str = "1.0.0";
const MODULES: [&str; 4] = ["accipiter", "ceyx", "menura", "mergus"];

type Sheets = BTreeMap<String, Vec<u8>>;

/// The sheet of an invented release of `module`, which accepts and provides nothing unless `change` says it.
fn sheet(module: &str, change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut sheet: Value = serde_json::from_str(SERVICE).expect("JSON");
    sheet["module"] = json!(module);
    sheet["version"] = json!(VERSION);
    sheet["source"]["tag"] = json!(format!("v{VERSION}"));
    sheet["source"]["repository"] = json!(format!("https://github.com/example-owner/{module}"));
    sheet["programs"] = json!([{ "name": module, "role": "main" }]);
    sheet["accepts"] = json!([]);
    sheet["provides"] = json!([]);
    change(&mut sheet);
    sheet.to_string().into_bytes()
}

fn sheets() -> Sheets {
    MODULES.map(|module| (module.to_owned(), sheet(module, |_| {}))).into()
}

/// The findings of a row that names `named`, when the modules published `published`, changed by `change`.
fn findings(named: &Sheets, published: &Sheets, change: impl FnOnce(&mut Value)) -> Vec<String> {
    let versions: BTreeMap<_, _> = named.keys().map(|module| (module, VERSION)).collect();
    let digests: BTreeMap<_, _> = named
        .iter()
        .map(|(module, sheet)| (module, Sha256::of(sheet).to_hex()))
        .collect();
    let absent = Module::ALL.map(Module::as_str);
    let absent: Vec<_> = absent.iter().filter(|module| !named.contains_key(**module)).collect();
    let mut row = json!({
        "ornis": "0.3.0", "status": "current", "delivery_contract": "1.0", "platforms": ["linux-x86-64"],
        "modules": versions, "sheets": digests, "not_included": absent, "bundled_provider": null,
        "tested_commit": "0123456789abcdef0123456789abcdef01234567",
    });
    change(&mut row);
    let table = Table::read(json!({ "table": 1, "rows": [row] }).to_string().as_bytes()).expect("a table");
    let findings = published_findings(&table.rows()[0], &|module, version| {
        assert_eq!(version.as_str(), VERSION);
        published.get(module.as_str()).cloned()
    });
    findings.iter().map(ToString::to_string).collect()
}

fn of(sheets: &Sheets) -> Vec<String> {
    findings(sheets, sheets, |_| {})
}

#[test]
fn cmp_2_5_a_row_whose_releases_fit_has_no_finding() {
    assert_eq!(of(&sheets()), Vec::<String>::new());
}

#[test]
fn cmp_2_5_case_16_a_row_whose_releases_do_not_fit_or_without_ceyx_is_found() {
    let mut other = sheets();
    let accepts = json!([{ "module": "accipiter", "versions": ">=2.0.0, <3.0.0", "contracts": [] }]);
    other.insert("ceyx".into(), sheet("ceyx", |sheet| sheet["accepts"] = accepts));
    assert_eq!(of(&other), ["ORN_CMP_NOT_FITTING ceyx accipiter"]);
    let accepts = json!([{ "module": "mergus", "versions": ">=1.0.0, <2.0.0",
        "contracts": [{ "name": "manifest", "versions": ">=1.0.0, <2.0.0" }] }]);
    other.insert("ceyx".into(), sheet("ceyx", |sheet| sheet["accepts"] = accepts));
    assert_eq!(of(&other), ["ORN_CMP_CONTRACT_ABSENT ceyx mergus manifest"]);
    other.remove("ceyx");
    assert_eq!(of(&other), ["ORN_CMP_ROW_INCOMPLETE ceyx"]);
}

#[test]
fn cmp_1_5_cmp_2_5_a_module_that_published_another_sheet_or_none_is_found() {
    let named = sheets();
    let mut published = sheets();
    published.insert(
        "mergus".into(),
        sheet("mergus", |sheet| sheet["accepts"] = json!([]).clone()),
    );
    assert!(findings(&named, &published, |_| {}).is_empty(), "the same bytes");
    published.get_mut("mergus").expect("a sheet").push(b'\n');
    assert_eq!(
        findings(&named, &published, |_| {}),
        ["mergus: another sheet than the one of the row"]
    );
    published.remove("mergus");
    let none = ["mergus: no valid sheet of that release"];
    assert_eq!(findings(&named, &published, |_| {}), none);
    // The row names it, but it is the sheet of another release.
    for wrong in [
        sheet("ceyx", |_| {}),
        sheet("mergus", |sheet| sheet["version"] = json!("1.0.1")),
        b"{}".to_vec(),
    ] {
        let mut named = sheets();
        named.insert("mergus".into(), wrong);
        assert_eq!(of(&named), none);
    }
}

#[test]
fn cmp_2_5_a_row_without_its_sheets_is_found_and_a_withdrawn_one_is_not_checked() {
    let named = sheets();
    let without = |row: &mut Value| drop(row.as_object_mut().expect("a row").remove("sheets"));
    assert_eq!(
        findings(&named, &named, without),
        ["the row does not name the sheet of each of its modules"]
    );
    let withdrawn = |row: &mut Value| {
        row["status"] = json!("withdrawn");
        row["withdrawn_for"] = json!(["GHSA-xxxx-xxxx-xxxx"]);
        row["move_to"] = json!(null);
    };
    assert!(findings(&named, &Sheets::new(), withdrawn).is_empty());
}

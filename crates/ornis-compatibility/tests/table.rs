//! The table, its rows and their order (CMP-1.1, CMP-1.2, CMP-1.3, CMP-7.2), with the test case 4
//! of `spec/platform/compatibility-table.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_compatibility::{CompatibilityCode, ModuleName, Status, Table, TableError, row_findings};
use ornis_findings::{Module, Version};
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("../../../spec/contracts/examples/compatibility-table-1/table.json");
const TABLE: &str = include_str!("../../../compatibility/table.json");

fn example() -> Value {
    serde_json::from_str(EXAMPLE).expect("the example is JSON")
}

fn read(table: &Value) -> Result<Table, TableError> {
    Table::read(table.to_string().as_bytes())
}

fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

#[test]
fn cmp_1_1_a_row_is_one_platform_set() {
    let table = read(&example()).expect("the example is a valid table");
    let row = &table.rows()[0];
    assert_eq!(row.set.delivery_contract.text(), "1.0");
    assert_eq!(row.set.release(Module::Accipiter), Some(&version("0.6.0")));
    assert_eq!(row.set.release(Module::Menura), None);
    assert_eq!(row.set.modules.len(), 3);
    assert!(row.set.bundled_provider.is_some());
    assert_eq!(table.rows()[1].set.bundled_provider, None);
}

#[test]
fn cmp_1_1_a_module_given_twice_is_refused() {
    let text = EXAMPLE.replacen(
        "\"accipiter\": \"0.6.0\",",
        "\"accipiter\": \"0.6.0\", \"accipiter\": \"0.5.0\",",
        1,
    );
    assert_ne!(text, EXAMPLE);
    assert_eq!(Table::read(text.as_bytes()), Err(TableError::Invalid { row: Some(0) }));
}

#[test]
fn cmp_1_1_a_row_without_its_bundled_provider_member_is_refused() {
    let mut table = example();
    table["rows"][1]
        .as_object_mut()
        .expect("a row")
        .remove("bundled_provider");
    assert_eq!(read(&table), Err(TableError::Invalid { row: Some(1) }));
}

#[test]
fn cmp_1_2_the_version_of_ornis_identifies_the_row() {
    let table = read(&example()).expect("a valid table");
    let row = table.row(&version("0.3.0")).expect("the row of 0.3.0");
    assert_eq!(row.set.release(Module::Accipiter), Some(&version("0.5.0")));
    let mut twice = example();
    twice["rows"][1]["ornis"] = json!("0.4.0");
    assert_eq!(read(&twice), Err(TableError::DuplicateRow { row: 1 }));
}

#[test]
fn cmp_1_3_test_case_4_a_row_without_accipiter_is_incomplete() {
    let mut table = example();
    table["rows"][0]["modules"]
        .as_object_mut()
        .expect("modules")
        .remove("accipiter");
    table["rows"][0]["not_included"] = json!(["accipiter", "menura", "nucifraga"]);
    let table = read(&table).expect("a valid table");
    let findings = row_findings(&table.rows()[0].set);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].code, CompatibilityCode::RowIncomplete);
    assert_eq!(findings[0].code.as_str(), "ORN_CMP_ROW_INCOMPLETE");
    assert_eq!(findings[0].missing, ModuleName(Module::Accipiter));
}

#[test]
fn cmp_1_3_a_row_with_mergus_accipiter_and_ceyx_is_complete() {
    let table = read(&example()).expect("a valid table");
    assert!(row_findings(&table.rows()[0].set).is_empty());
}

#[test]
fn cmp_1_3_a_row_states_every_module_it_does_not_include() {
    let mut unstated = example();
    unstated["rows"][0]["not_included"] = json!(["menura"]);
    assert_eq!(read(&unstated), Err(TableError::ModulesNotStated { row: 0 }));
    let mut both = example();
    both["rows"][0]["not_included"] = json!(["ceyx", "menura", "nucifraga"]);
    assert_eq!(read(&both), Err(TableError::ModulesNotStated { row: 0 }));
}

#[test]
fn cmp_7_2_rows_are_newest_first_with_their_status() {
    let table = read(&example()).expect("a valid table");
    let versions: Vec<&str> = table.rows().iter().map(|row| row.ornis.as_str()).collect();
    assert_eq!(versions, ["0.4.0", "0.3.0"]);
    assert_eq!(table.rows()[0].status, Status::Current);
    let Status::Withdrawn { withdrawn_for, move_to } = &table.rows()[1].status else {
        panic!("the row 0.3.0 is withdrawn");
    };
    assert_eq!(withdrawn_for[0].as_str(), "GHSA-xxxx-xxxx-xxxx");
    assert_eq!(move_to.as_ref(), Some(&version("0.4.0")));
}

#[test]
fn cmp_7_2_an_older_row_first_is_refused() {
    let mut table = example();
    table["rows"].as_array_mut().expect("rows").reverse();
    assert_eq!(read(&table), Err(TableError::NotNewestFirst { row: 1 }));
}

#[test]
fn cmp_7_2_a_pre_release_comes_after_its_release() {
    let mut table = example();
    table["rows"][1]["ornis"] = json!("0.4.0-rc.1");
    assert!(read(&table).is_ok());
    table["rows"][1]["ornis"] = json!("0.4.1-rc.1");
    assert_eq!(read(&table), Err(TableError::NotNewestFirst { row: 1 }));
}

#[test]
fn cmp_7_2_withdrawn_members_only_on_a_withdrawn_row() {
    let mut current = example();
    current["rows"][0]["move_to"] = json!(null);
    assert_eq!(read(&current), Err(TableError::Invalid { row: Some(0) }));
    let mut withdrawn = example();
    withdrawn["rows"][1].as_object_mut().expect("a row").remove("move_to");
    assert_eq!(read(&withdrawn), Err(TableError::Invalid { row: Some(1) }));
}

#[test]
fn cmp_7_2_a_field_the_schema_does_not_define_is_refused() {
    let mut table = example();
    table["rows"][0]["homepage"] = json!("https://example.com");
    assert_eq!(read(&table), Err(TableError::Invalid { row: None }));
    let mut other = example();
    other["table"] = json!(2);
    assert_eq!(read(&other), Err(TableError::Invalid { row: None }));
}

#[test]
fn cmp_7_2_the_table_of_ornis_has_no_rows_yet() {
    let table = Table::read(TABLE.as_bytes()).expect("compatibility/table.json is a valid table");
    assert!(table.rows().is_empty());
}

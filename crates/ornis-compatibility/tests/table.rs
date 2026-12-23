//! The table, its rows and their order (CMP-1.1, CMP-1.2, CMP-1.3, CMP-7.2), with the test case 4
//! of `spec/platform/compatibility-table.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_compatibility::{CompatibilityCode, ModuleName, SourceTable, Status, Table, TableError, row_findings};
use ornis_findings::{Module, Version};
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("data/table.json");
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

/// The table with a field that the reader does not know at every level: the table, a row and the
/// bundled provider of a row; and the row that has it.
fn with_unknown_fields() -> [(Value, Option<usize>); 3] {
    let later = json!({"es": ["x"], "table": 7});
    let mut in_the_table = example();
    in_the_table["generated_by"] = later.clone();
    let mut in_a_row = example();
    in_a_row["rows"][1]["homepage"] = later.clone();
    let mut in_the_provider = example();
    in_the_provider["rows"][0]["bundled_provider"]["homepage"] = later;
    [(in_the_table, None), (in_a_row, Some(1)), (in_the_provider, Some(0))]
}

#[test]
fn cmp_7_4_case_12_the_reader_ignores_a_field_that_it_does_not_know() {
    let known = read(&example()).expect("a valid table");
    for (table, _) in with_unknown_fields() {
        assert_eq!(read(&table).as_ref(), Ok(&known));
    }
}

#[test]
fn cmp_7_4_case_12_the_writer_refuses_a_field_that_it_does_not_know() {
    let source = |table: &Value| SourceTable::read(table.to_string().as_bytes());
    let known = source(&example()).expect("a table to publish");
    assert_eq!(Ok(known.table()), read(&example()).as_ref());
    for (table, row) in with_unknown_fields() {
        assert_eq!(source(&table), Err(TableError::UnknownField { row }));
    }
}

#[test]
fn cmp_7_4_the_reader_refuses_a_wrong_type_and_another_value_of_table() {
    for other in [json!(2), json!(0), json!("1"), json!(1.5), json!(null)] {
        let mut table = example();
        table["table"] = other;
        assert_eq!(read(&table), Err(TableError::Invalid { row: None }));
    }
    for (field, wrong) in [
        ("ornis", json!(4)),
        ("modules", json!([])),
        ("platforms", json!("linux-x86-64")),
        ("bundled_provider", json!("pocket-id")),
    ] {
        let mut table = example();
        table["rows"][0][field] = wrong;
        assert_eq!(read(&table), Err(TableError::Invalid { row: None }), "{field}");
    }
}

#[test]
fn cmp_7_4_a_known_field_given_twice_is_refused() {
    for (once, twice) in [
        ("\"table\": 1,", "\"table\": 1, \"table\": 1,"),
        ("\"ornis\": \"0.4.0\",", "\"ornis\": \"0.4.0\", \"ornis\": \"0.4.0\","),
    ] {
        let text = EXAMPLE.replacen(once, twice, 1);
        assert_ne!(text, EXAMPLE);
        assert_eq!(Table::read(text.as_bytes()), Err(TableError::Invalid { row: None }));
    }
}

#[test]
fn cmp_7_4_both_published_examples_are_read() {
    for example in [
        include_str!("../../../spec/contracts/examples/compatibility-table-1/table.json"),
        include_str!("../../../spec/contracts/examples/compatibility-table-1/table-from-0-4-0.json"),
    ] {
        assert!(Table::read(example.as_bytes()).is_ok());
    }
}

#[test]
fn cmp_7_2_the_table_of_ornis_has_no_rows_yet() {
    let table = Table::read(TABLE.as_bytes()).expect("compatibility/table.json is a valid table");
    assert!(table.rows().is_empty());
}

//! The publication of the table (CMP-7.1), with the test case 8 of
//! `spec/platform/compatibility-table.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_compatibility::{SourceTable, Table, publish};
use ornis_findings::Version;
use serde_json::Value;

const EXAMPLE: &str = include_str!("data/table.json");
const SCHEMA: &str = include_str!("../../../spec/contracts/schemas/compatibility-table-1.schema.json");
const TABLE: &str = include_str!("../../../compatibility/table.json");

fn example() -> SourceTable {
    SourceTable::read(EXAMPLE.as_bytes()).expect("the example is a valid table")
}

fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

/// The page of the example, written here so that every platform compares with the same bytes.
const EXAMPLE_PAGE: &str = "# ornis-0.4.0-compatibility\n\n\
| ornis | status | delivery_contract | platforms | modules | sheets | not_included | bundled_provider | tested_commit | withdrawn_for | move_to |\n\
|---|---|---|---|---|---|---|---|---|---|---|\n\
| 0.4.0 | current | 1.0 | linux-x86-64, macos-x86-64, macos-arm64, windows-x86-64 | accipiter 0.6.0, ceyx 0.4.0, menura 1.6.1, mergus 0.9.0 | accipiter 0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a, ceyx 0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c, menura 0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e, mergus 0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f | nucifraga | pocket-id 1.0.0, https://github.com/example/pocket-id/.github/workflows/release.yml@refs/tags/v1.0.0 | 0123456789abcdef0123456789abcdef01234567 |  |  |\n\
| 0.3.0 | withdrawn | 1.0 | linux-x86-64, macos-x86-64, macos-arm64, windows-x86-64 | accipiter 0.5.0, ceyx 0.4.0, menura 1.6.1, mergus 0.9.0 | accipiter 0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a, ceyx 0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c, menura 0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e, mergus 0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f | nucifraga |  | 89abcdef0123456789abcdef0123456789abcdef | GHSA-xxxx-xxxx-xxxx | 0.4.0 |\n";

#[test]
fn cmp_7_1_test_case_8_the_same_data_gives_byte_identical_files() {
    let first = publish(&example(), &version("0.4.0")).expect("published");
    let second = publish(&example(), &version("0.4.0")).expect("published");
    assert_eq!(first, second);
    assert_eq!(first.json, EXAMPLE, "the JSON is the example, byte for byte");
    assert_eq!(first.page, EXAMPLE_PAGE);
}

#[test]
fn cmp_7_1_the_files_are_named_after_the_release_of_ornis() {
    let publication = publish(&example(), &version("0.4.0")).expect("published");
    assert_eq!(publication.json_name, "ornis-0.4.0-compatibility.json");
    assert_eq!(publication.page_name, "ornis-0.4.0-compatibility.md");
}

#[test]
fn cmp_7_1_the_json_is_valid_against_its_schema_and_reads_back() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
    let validator = jsonschema::validator_for(&schema).expect("the schema compiles");
    for table in [
        example(),
        SourceTable::read(TABLE.as_bytes()).expect("the table of ornis"),
    ] {
        let publication = publish(&table, &version("0.1.0")).expect("published");
        let json: Value = serde_json::from_str(&publication.json).expect("JSON");
        assert!(validator.is_valid(&json));
        assert_eq!(Table::read(publication.json.as_bytes()).as_ref(), Ok(table.table()));
    }
}

#[test]
fn cmp_7_1_the_table_of_ornis_publishes_an_empty_table() {
    let table = SourceTable::read(TABLE.as_bytes()).expect("the table of ornis");
    let publication = publish(&table, &version("0.1.0")).expect("published");
    assert_eq!(publication.json, "{\n  \"table\": 1,\n  \"rows\": []\n}\n");
    assert_eq!(publication.json, TABLE);
    assert!(
        publication
            .page
            .ends_with("|---|---|---|---|---|---|---|---|---|---|---|\n")
    );
}

#[test]
fn cmp_7_1_a_value_never_breaks_the_page() {
    let text = EXAMPLE.replacen("\"pocket-id\"", "\"pocket|id\\nnext\"", 1);
    let table = SourceTable::read(text.as_bytes()).expect("a valid table");
    let publication = publish(&table, &version("0.4.0")).expect("published");
    assert!(publication.page.contains("pocket\\|id\\u{000a}next 1.0.0"));
    assert_eq!(publication.page.lines().count(), EXAMPLE_PAGE.lines().count());
}

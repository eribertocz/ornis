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
    assert_eq!(row.set.delivery_contract.text(), "1.1");
    assert_eq!(row.set.release(Module::Accipiter), Some(&version("0.6.0")));
    assert_eq!(row.set.release(Module::Nucifraga), None);
    assert_eq!(row.set.modules.len(), 4);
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

/// The example, whose first row does not include `module`.
fn without(module: &str) -> Value {
    let mut table = example();
    let row = &mut table["rows"][0];
    for field in ["modules", "sheets"] {
        row[field].as_object_mut().expect("an object").remove(module);
    }
    row["not_included"] = json!([module, "nucifraga"]);
    table
}

#[test]
fn cmp_1_3_test_case_4_a_row_without_accipiter_and_one_without_menura_are_incomplete() {
    for module in [Module::Accipiter, Module::Menura, Module::Mergus, Module::Ceyx] {
        let table = read(&without(module.as_str())).expect("a valid table");
        let findings = row_findings(&table.rows()[0].set);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code, CompatibilityCode::RowIncomplete);
        assert_eq!(findings[0].code.as_str(), "ORN_CMP_ROW_INCOMPLETE");
        assert_eq!(findings[0].missing, ModuleName(module));
    }
}

#[test]
fn cmp_1_3_a_row_with_the_four_modules_is_complete() {
    let table = read(&example()).expect("a valid table");
    assert!(row_findings(&table.rows()[0].set).is_empty());
}

/// What a table gives to the reader and to the writer, which refuse the same rows.
fn refused(table: &Value) -> TableError {
    let error = read(table).expect_err("refused by the reader");
    let written = SourceTable::read(table.to_string().as_bytes());
    assert_eq!(written, Err(error), "the writer");
    error
}

/// The object at `place` of the row `row` of the example without its member `member`.
fn without_member(row: usize, place: &str, member: &str) -> Value {
    let mut table = example();
    let object = table["rows"][row].pointer_mut(place).and_then(Value::as_object_mut);
    object.expect("an object").remove(member).expect("a member");
    table
}

/// Case 15. The version of `ornis` of the row changes nothing: no reader knows an earlier form (PRI-13).
#[test]
fn cmp_1_5_case_15_a_row_names_the_sheet_of_each_of_its_modules_and_of_no_other() {
    for ornis in ["0.3.0", "0.3.0-rc.1", "0.2.9"] {
        let of_version = |mut table: Value| {
            table["rows"][1]["ornis"] = json!(ornis);
            table
        };
        assert!(read(&of_version(example())).is_ok());
        let without = of_version(without_member(1, "", "sheets"));
        assert_eq!(refused(&without), TableError::Invalid { row: None });
        let one_missing = of_version(without_member(1, "/sheets", "ceyx"));
        assert_eq!(refused(&one_missing), TableError::SheetsNotStated { row: 1 });
        let mut one_more = of_version(example());
        one_more["rows"][1]["sheets"]["nucifraga"] = json!("0b".repeat(32));
        assert_eq!(refused(&one_more), TableError::SheetsNotStated { row: 1 });
    }
    let table = read(&example()).expect("a valid table");
    let sheet = table.rows()[0].sheet(Module::Ceyx).expect("a sheet");
    assert_eq!(sheet.to_hex(), "0c".repeat(32));
    assert_eq!(table.rows()[0].sheet(Module::Nucifraga), None);
}

/// Case 15.
#[test]
fn idp_4_3_case_15_a_provider_without_its_files_is_refused() {
    let without = without_member(0, "/bundled_provider", "files");
    assert_eq!(refused(&without), TableError::Invalid { row: None });
}

/// Case 15.
#[test]
fn acs_1_11_case_15_a_client_without_scopes_is_refused() {
    let without = without_member(0, "/clients/ceyx", "scopes");
    assert_eq!(refused(&without), TableError::Invalid { row: None });
}

/// Every row has the field, also when no module of it signs persons in.
#[test]
fn idp_7_10_a_row_without_its_clients_is_refused() {
    let without = without_member(1, "", "clients");
    assert_eq!(refused(&without), TableError::Invalid { row: None });
    let mut none = example();
    none["rows"][1]["clients"] = json!({});
    let none = read(&none).expect("a valid table");
    assert_eq!(none.rows()[1].client(Module::Ceyx), None);
}

#[test]
fn cmp_1_5_a_sheet_that_is_no_digest_or_of_no_module_is_refused() {
    for (module, digest) in [
        ("ceyx", json!("0C".repeat(32))),
        ("ceyx", json!("0c")),
        ("other", json!("0c".repeat(32))),
    ] {
        let mut table = example();
        table["rows"][0]["sheets"][module] = digest;
        assert_eq!(read(&table), Err(TableError::Invalid { row: Some(0) }));
    }
    let text = EXAMPLE.replacen(
        "\"sheets\": {",
        &format!("\"sheets\": {{ \"ceyx\": \"{}\",", "0c".repeat(32)),
        1,
    );
    assert_eq!(Table::read(text.as_bytes()), Err(TableError::Invalid { row: Some(0) }));
}

#[test]
fn acs_1_11_a_client_states_the_scopes_that_it_asks_for() {
    let table = with_clients();
    let written = SourceTable::read(table.to_string().as_bytes()).expect("written");
    let scopes = |table: &Table, module| -> Vec<&'static str> {
        let client = table.rows()[0].client(module).expect("a client");
        client.scopes.iter().map(|scope| scope.as_str()).collect()
    };
    assert_eq!(
        scopes(written.table(), Module::Ceyx),
        ["accipiter:discover", "accipiter:query"]
    );
    for wrong in [
        json!([]),
        json!(["accipiter:everything"]),
        json!(["accipiter:query", "accipiter:query"]),
    ] {
        let mut table = with_clients();
        table["rows"][0]["clients"]["ceyx"]["scopes"] = wrong;
        assert_eq!(read(&table), Err(TableError::Invalid { row: Some(0) }));
    }
}

#[test]
fn cmp_1_3_a_row_states_every_module_it_does_not_include() {
    let mut unstated = example();
    unstated["rows"][0]["not_included"] = json!([]);
    assert_eq!(read(&unstated), Err(TableError::ModulesNotStated { row: 0 }));
    let mut both = example();
    both["rows"][0]["not_included"] = json!(["ceyx", "nucifraga"]);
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

/// The example, whose first row has the client of two modules.
fn with_clients() -> Value {
    let mut table = example();
    let row = &mut table["rows"][0];
    row["clients"] = json!({
        "nucifraga": { "redirect_paths": ["/back"], "sign_out_paths": [], "back_channel_logout_path": null,
            "offline_access": false, "scopes": ["accipiter:audit"] },
        "ceyx": { "redirect_paths": ["/signin/return"], "sign_out_paths": ["/"],
            "back_channel_logout_path": "/backchannel-logout", "offline_access": true,
            "scopes": ["accipiter:discover", "accipiter:query"] },
    });
    table
}

#[test]
fn idp_4_3_idp_7_10_the_program_of_the_provider_and_the_clients_are_read_and_published() {
    let table = read(&with_clients()).expect("a valid table");
    let row = &table.rows()[0];
    let provider = row.set.bundled_provider.as_ref().expect("a provider");
    let platform = row.set.platforms[0];
    assert_eq!(provider.file(platform).expect("its program").sha256, "0a".repeat(32));
    let ceyx = row.client(Module::Ceyx).expect("a client");
    assert_eq!(ceyx.redirect_paths[0].as_str(), "/signin/return");
    assert!(ceyx.offline_access);
    assert_eq!(row.client(Module::Accipiter), None, "a module without an entry");
    let published = ornis_compatibility::table_json(&table).expect("JSON");
    assert_eq!(Table::read(published.as_bytes()).as_ref(), Ok(&table));
}

/// Case 5t.
#[test]
fn idp_7_10_case_5t_a_path_that_leaves_the_module_refuses_the_row() {
    let long = format!("/{}", "a".repeat(200));
    let paths = [
        "//other.example",
        "/../x",
        "/a/..",
        "/x?y=1",
        "/x#y",
        "x",
        "",
        "https://other.example",
        "/*",
        "/a\\b",
        "/a b",
        "/%2e%2e/x",
        "/\u{e9}",
        long.as_str(),
    ];
    for path in paths {
        for (field, value) in [
            ("redirect_paths", json!([path])),
            ("sign_out_paths", json!([path])),
            ("back_channel_logout_path", json!(path)),
        ] {
            let mut table = with_clients();
            table["rows"][0]["clients"]["ceyx"][field] = value;
            assert_eq!(
                read(&table),
                Err(TableError::Invalid { row: Some(0) }),
                "{field} {path}"
            );
        }
    }
    for change in [json!([]), json!(["/a", "/a"])] {
        let mut table = with_clients();
        table["rows"][0]["clients"]["ceyx"]["redirect_paths"] = change;
        assert_eq!(read(&table), Err(TableError::Invalid { row: Some(0) }));
    }
}

#[test]
fn idp_4_3_the_program_of_the_provider_is_one_for_each_platform() {
    let changes: [&dyn Fn(&mut Value); 5] = [
        &|files| drop(files.as_array_mut().expect("a list").pop()),
        &|files| files[0]["sha256"] = json!("0A".repeat(32)),
        &|files| files[0]["name"] = json!("../pocket-id"),
        &|files| files[0]["platform"] = json!("plan9"),
        &|files| {
            let again = files[0].clone();
            files.as_array_mut().expect("a list").push(again);
        },
    ];
    for (number, change) in changes.into_iter().enumerate() {
        let mut table = with_clients();
        change(&mut table["rows"][0]["bundled_provider"]["files"]);
        assert_eq!(read(&table), Err(TableError::Invalid { row: Some(0) }), "{number}");
    }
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

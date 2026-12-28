//! The kind of version of `ornis` a new row needs (CMP-1.4), with the test case 5 of
//! `spec/platform/compatibility-table.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_compatibility::{OrnisChange, PlatformSet, Table, UnclassifiedChange, VersionKind, version_kind};
use ornis_findings::Module;
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("data/table.json");

/// The platform set of the first row of the example, changed by `change`.
fn set(change: impl FnOnce(&mut Value)) -> PlatformSet {
    let mut table: Value = serde_json::from_str(EXAMPLE).expect("the example is JSON");
    let rows = table["rows"].as_array_mut().expect("rows");
    rows.truncate(1);
    change(&mut rows[0]);
    let table = Table::read(table.to_string().as_bytes()).expect("a valid table");
    table.rows()[0].set.clone()
}

fn ceyx(version: &str) -> impl FnOnce(&mut Value) {
    let version = version.to_owned();
    move |row| row["modules"]["ceyx"] = json!(version)
}

#[test]
fn cmp_1_4_test_case_5_only_ceyx_0_2_0_to_0_2_1_is_a_patch() {
    let kind = version_kind(&set(ceyx("0.2.0")), &set(ceyx("0.2.1")), OrnisChange::Invisible);
    assert_eq!(kind, Ok(VersionKind::Patch));
}

#[test]
fn cmp_1_4_only_ornis_without_a_visible_change_is_a_patch() {
    let same = set(|_| {});
    assert_eq!(
        version_kind(&same, &same, OrnisChange::Invisible),
        Ok(VersionKind::Patch)
    );
}

#[test]
fn cmp_1_4_a_patch_release_of_the_bundled_provider_is_a_patch() {
    let next = set(|row| row["bundled_provider"]["version"] = json!("1.0.1"));
    assert_eq!(
        version_kind(&set(|_| {}), &next, OrnisChange::Invisible),
        Ok(VersionKind::Patch)
    );
}

#[test]
fn cmp_1_4_a_minor_release_a_module_added_or_a_feature_is_a_minor() {
    let previous = set(|_| {});
    let minor = set(ceyx("0.5.0"));
    assert_eq!(
        version_kind(&previous, &minor, OrnisChange::Invisible),
        Ok(VersionKind::Minor)
    );
    let added = set(|row| {
        row["modules"]["nucifraga"] = json!("0.1.0");
        row["sheets"]["nucifraga"] = json!("0b".repeat(32));
        row["not_included"] = json!([]);
    });
    assert_eq!(
        version_kind(&previous, &added, OrnisChange::Invisible),
        Ok(VersionKind::Minor)
    );
    assert_eq!(
        version_kind(&previous, &previous, OrnisChange::Feature),
        Ok(VersionKind::Minor)
    );
}

#[test]
fn cmp_1_4_a_major_release_a_new_major_c6_or_a_customer_action_is_a_major() {
    let previous = set(|_| {});
    let major = set(ceyx("1.0.0"));
    assert_eq!(
        version_kind(&previous, &major, OrnisChange::Invisible),
        Ok(VersionKind::Major)
    );
    let contract = set(|row| row["delivery_contract"] = json!("2.0"));
    assert_eq!(
        version_kind(&previous, &contract, OrnisChange::Invisible),
        Ok(VersionKind::Major)
    );
    assert_eq!(
        version_kind(&previous, &previous, OrnisChange::CustomerAction),
        Ok(VersionKind::Major)
    );
}

#[test]
fn cmp_1_4_the_largest_change_decides() {
    let previous = set(|_| {});
    let next = set(|row| {
        row["modules"]["ceyx"] = json!("0.4.1");
        row["modules"]["mergus"] = json!("0.10.0");
    });
    assert_eq!(
        version_kind(&previous, &next, OrnisChange::Invisible),
        Ok(VersionKind::Minor)
    );
}

#[test]
fn cmp_1_4_a_change_the_table_does_not_classify_gives_no_kind() {
    let previous = set(|_| {});
    let removed = set(|row| {
        for field in ["modules", "sheets"] {
            row[field].as_object_mut().expect("an object").remove("mergus");
        }
        row["not_included"] = json!(["mergus", "nucifraga"]);
    });
    assert_eq!(
        version_kind(&previous, &removed, OrnisChange::Invisible),
        Err(UnclassifiedChange::ModuleRemoved(Module::Mergus))
    );
    let older = set(ceyx("0.3.9"));
    assert_eq!(
        version_kind(&previous, &older, OrnisChange::Invisible),
        Err(UnclassifiedChange::ModuleNotNewer(Module::Ceyx))
    );
    let contract = set(|row| row["delivery_contract"] = json!("1.2"));
    assert_eq!(
        version_kind(&previous, &contract, OrnisChange::Invisible),
        Err(UnclassifiedChange::ContractMinor)
    );
    let platforms = set(|row| {
        row["platforms"] = json!(["linux-x86-64"]);
        let files = row["bundled_provider"]["files"].as_array_mut().expect("a list");
        files.retain(|file| file["platform"] == "linux-x86-64");
    });
    assert_eq!(
        version_kind(&previous, &platforms, OrnisChange::Invisible),
        Err(UnclassifiedChange::Platforms)
    );
    let provider = set(|row| row["bundled_provider"]["version"] = json!("1.1.0"));
    assert_eq!(
        version_kind(&previous, &provider, OrnisChange::Invisible),
        Err(UnclassifiedChange::BundledProvider)
    );
}

//! A sheet of C6 1.1 (DLV-6.8, DLV-10.8), with the test cases 14b, 14d and 14e
//! of `spec/delivery/release-sheet.md`.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

mod support;

use ornis_findings::{DeliveryContract, Module};
use ornis_release_sheet::{BackupWhile, ReleaseSheet, schema_for};
use ornis_test_fixtures::Release;
use serde_json::{Value, json};
use support::{findings, invalid, read, read_bytes};

const EXAMPLE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
const SCHEMA: &str = include_str!("../../../spec/contracts/schemas/release-sheet-1.schema.json");
const PEER_PLACES: &str = "/configuration/bindings/peer_places";

/// The service release, whose sheet has none of the optional fields of C6 1.1.
fn service() -> Release {
    Release::service()
}

fn place_of(module: &str) -> Value {
    json!({"module": module, "place": "published", "key": "mergus.catalog_url"})
}

fn example() -> ReleaseSheet {
    read_bytes(EXAMPLE.as_bytes()).expect("the published example of 1.1")
}

#[test]
fn dlv_14_3_the_versions_of_c6_this_check_knows_are_those_of_the_schema() {
    let schema: Value = serde_json::from_str(SCHEMA).expect("JSON");
    let known: Vec<&str> = DeliveryContract::ALL.iter().map(|contract| contract.as_str()).collect();
    assert_eq!(schema["properties"]["delivery_contract"]["enum"], json!(known));
    for contract in DeliveryContract::ALL {
        assert_eq!(schema_for(contract), SCHEMA);
        assert_eq!(DeliveryContract::parse(contract.as_str()), Some(contract));
    }
}

#[test]
fn dlv_6_8_case_14b_a_sheet_of_1_1_without_the_optional_fields() {
    let sheet = read(service()).expect("a valid sheet");
    assert_eq!(sheet.delivery_contract(), DeliveryContract::V1_1);
    let bindings = &sheet.configuration().expect("a configuration").bindings;
    assert!(bindings.peer_places.is_empty());
    assert!(!bindings.loopback_http);
    let issuer_keys = bindings.issuer_keys.as_ref().expect("issuer keys");
    assert_eq!(issuer_keys.scope_claim, None);
    assert_eq!(sheet.backup_while(), Some(BackupWhile::Stopped));
    let tool = read(Release::tool()).expect("a valid sheet");
    assert_eq!(tool.backup_while(), None);
}

#[test]
fn dlv_6_8_case_14b_a_sheet_of_1_1_with_the_four_optional_fields() {
    let sheet = example();
    assert_eq!(sheet.delivery_contract(), DeliveryContract::V1_1);
    let bindings = &sheet.configuration().expect("a configuration").bindings;
    let issuer_keys = bindings.issuer_keys.as_ref().expect("issuer keys");
    let scope_claim = issuer_keys.scope_claim.as_ref().map(|key| key.as_str());
    assert_eq!(scope_claim, Some("scope_claim"));
    assert!(bindings.loopback_http);
    let [place] = bindings.peer_places.as_slice() else {
        panic!("one place: {:?}", bindings.peer_places);
    };
    assert_eq!(place.module, Module::Mergus);
    assert_eq!(place.place.as_str(), "published");
    assert_eq!(place.key.as_str(), "mergus.catalog_url");
}

#[test]
fn dlv_10_8_the_states_of_the_service_in_which_the_backup_command_works() {
    assert_eq!(example().backup_while(), Some(BackupWhile::Both));
    for (text, expected) in [
        ("running", BackupWhile::Running),
        ("stopped", BackupWhile::Stopped),
        ("both", BackupWhile::Both),
    ] {
        let sheet = read(service().with_sheet_value("/backup/while", json!(text))).expect("a valid sheet");
        assert_eq!(sheet.backup_while(), Some(expected));
    }
    let other = service().with_sheet_value("/backup/while", json!("always"));
    assert_eq!(findings(other), [invalid("DLV-5.1", "/backup/while")]);
}

#[test]
fn dlv_10_8_case_14e_backup_while_only_with_the_method_commands() {
    for method in ["stopped_copy", "none"] {
        let release = service()
            .with_sheet_value("/backup/method", json!(method))
            .with_sheet_value("/backup/while", json!("both"));
        assert_eq!(findings(release), [invalid("DLV-5.1", "/backup/method")], "{method}");
    }
}

#[test]
fn dlv_6_8_case_14d_a_place_of_the_module_of_the_sheet() {
    let release = service().with_sheet_value(PEER_PLACES, json!([place_of("mergus"), place_of("accipiter")]));
    let location = format!("{PEER_PLACES}/1/module");
    assert_eq!(findings(release), [invalid("DLV-6.8", &location)]);
}

#[test]
fn dlv_6_8_a_place_of_another_form() {
    let mut extra = place_of("mergus");
    extra["path"] = json!("/x");
    let release = service().with_sheet_value(PEER_PLACES, json!([extra]));
    let location = format!("{PEER_PLACES}/0/path");
    assert_eq!(findings(release), [invalid("DLV-5.2", &location)]);
    for value in [
        json!([place_of("ornis")]),
        json!([{"module": "mergus"}]),
        json!({}),
        json!(null),
    ] {
        let release = service().with_sheet_value(PEER_PLACES, value.clone());
        let found = findings(release);
        assert!(
            found.iter().all(|(_, rule, _)| *rule == "DLV-5.1"),
            "{value}: {found:?}"
        );
    }
    let twice = json!([place_of("mergus"), place_of("mergus")]);
    let release = service().with_sheet_value(PEER_PLACES, twice);
    assert_eq!(findings(release), [invalid("DLV-5.1", PEER_PLACES)]);
}

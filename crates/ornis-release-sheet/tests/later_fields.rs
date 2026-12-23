//! The fields that C6 1.1 adds, in a sheet that declares 1.0 (DLV-5.2), with the test case 14c
//! and the first half of 14e of `spec/delivery/release-sheet.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_release_sheet::BackupWhile;
use ornis_test_fixtures::Release;
use serde_json::{Value, json};
use support::{findings, invalid, read};

const PEER_PLACES: &str = "/configuration/bindings/peer_places";

/// The fields that 1.1 adds, each with a right value.
fn later_fields() -> [(&'static str, Value); 4] {
    [
        (
            PEER_PLACES,
            json!([{"module": "mergus", "place": "published", "key": "mergus.catalog_url"}]),
        ),
        ("/configuration/bindings/loopback_http", json!(true)),
        ("/configuration/bindings/issuer_keys/scope_claim", json!("scope_claim")),
        ("/backup/while", json!("both")),
    ]
}

#[test]
fn dlv_5_2_case_14c_a_sheet_of_1_0_with_peer_places() {
    let [(field, value), ..] = later_fields();
    let release = Release::service().with_sheet_value(field, value);
    assert_eq!(findings(release), [invalid("DLV-5.2", PEER_PLACES)]);
}

#[test]
fn dlv_10_8_case_14e_a_sheet_of_1_0_with_backup_while() {
    for method in ["commands", "stopped_copy", "none"] {
        let release = Release::service()
            .with_sheet_value("/backup/method", json!(method))
            .with_sheet_value("/backup/while", json!("stopped"));
        assert_eq!(findings(release), [invalid("DLV-5.2", "/backup/while")], "{method}");
    }
}

#[test]
fn dlv_5_2_every_field_of_1_1_is_unknown_to_1_0_whatever_its_value() {
    for (field, value) in later_fields() {
        for value in [value, json!(null), json!(7), json!([{"module": "accipiter"}])] {
            let release = Release::service().with_sheet_value(field, value);
            assert_eq!(findings(release), [invalid("DLV-5.2", field)]);
        }
    }
}

#[test]
fn dlv_6_8_and_dlv_10_8_what_a_sheet_of_1_0_leaves_unsaid() {
    let sheet = read(Release::service()).expect("a valid sheet");
    let bindings = &sheet.configuration().expect("a configuration").bindings;
    assert!(bindings.peer_places.is_empty());
    assert!(!bindings.loopback_http);
    let issuer_keys = bindings.issuer_keys.as_ref().expect("issuer keys");
    assert_eq!(issuer_keys.scope_claim, None);
    assert_eq!(sheet.backup_while(), Some(BackupWhile::Stopped));
    let tool = read(Release::tool()).expect("a valid sheet");
    assert_eq!(tool.backup_while(), None);
}

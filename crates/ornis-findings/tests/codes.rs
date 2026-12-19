//! The finding codes of the crate are exactly the delivery codes of the registry (ENG-1.6).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::Code;
use std::path::Path;

fn registry_delivery_codes() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/reference/codes.md");
    let text = std::fs::read_to_string(path).expect("the registry of codes is readable");
    let mut codes: Vec<String> = text
        .lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split('`').next())
        .filter(|code| code.starts_with("ORN_DLV_"))
        .map(str::to_owned)
        .collect();
    codes.sort();
    codes
}

#[test]
fn eng_1_6_the_codes_are_the_delivery_codes_of_the_registry() {
    let mut codes: Vec<String> = Code::ALL.iter().map(|code| code.as_str().to_owned()).collect();
    codes.sort();
    assert_eq!(codes, registry_delivery_codes());
}

#[test]
fn eng_1_6_every_code_is_listed_once() {
    let mut codes: Vec<&str> = Code::ALL.iter().map(|code| code.as_str()).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), Code::ALL.len());
}

#[test]
fn eng_1_6_a_code_serializes_as_its_registry_text() {
    let text = serde_json::to_string(&Code::SheetMissing).expect("a code serializes");
    assert_eq!(text, "\"ORN_DLV_SHEET_MISSING\"");
}

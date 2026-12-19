//! The rule and the file of a finding hold only values the report accepts (DLV-14.5): every
//! rule matches the pattern of `delivery-report-1.schema.json` and is a rule of the
//! specification, and a file name is never empty.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::{ReleaseFileName, Rule};
use std::collections::BTreeSet;
use std::path::Path;

/// `^DLV-[0-9]+\.[0-9]+$`, the pattern of `rule` in the report schema.
fn matches_rule_pattern(identifier: &str) -> bool {
    let Some(number) = identifier.strip_prefix("DLV-") else {
        return false;
    };
    let Some((section, item)) = number.split_once('.') else {
        return false;
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(section) && digits(item)
}

fn index_rules() -> BTreeSet<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/INDEX.md");
    let text = std::fs::read_to_string(path).expect("the index of the specification is readable");
    text.lines()
        .filter_map(|line| line.strip_prefix("| "))
        .filter_map(|rest| rest.split(' ').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn dlv_14_5_every_rule_matches_the_pattern_of_the_report() {
    for rule in Rule::ALL {
        assert!(matches_rule_pattern(rule.as_str()), "{}", rule.as_str());
    }
}

#[test]
fn dlv_14_5_the_rule_pattern_refuses_what_the_schema_refuses() {
    for invalid in ["DLV-14", "CMP-1.1", "DLV-5.", "DLV-.4", "DLV-5.4a", ""] {
        assert!(!matches_rule_pattern(invalid), "{invalid}");
    }
}

#[test]
fn dlv_14_5_every_rule_is_a_rule_of_the_index() {
    let index = index_rules();
    for rule in Rule::ALL {
        assert!(index.contains(rule.as_str()), "{}", rule.as_str());
    }
}

#[test]
fn dlv_14_5_every_rule_is_listed_once() {
    let rules: BTreeSet<&str> = Rule::ALL.iter().map(|rule| rule.as_str()).collect();
    assert_eq!(rules.len(), Rule::ALL.len());
}

#[test]
fn dlv_14_5_an_empty_file_name_is_refused() {
    assert!(ReleaseFileName::new("").is_none());
    let name = ReleaseFileName::new("ceyx-0.3.0.cdx.json").expect("a non-empty name");
    assert_eq!(name.as_str(), "ceyx-0.3.0.cdx.json");
}

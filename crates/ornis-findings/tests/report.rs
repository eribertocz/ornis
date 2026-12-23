//! The report of the delivery check: its form, the order of its findings and its bytes
//! (`spec/delivery/check.md`, DLV-14.5, DLV-14.6, test cases 3, 4, 4b and 4c).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::{
    Code, Deliverer, DeliveryContract, Finding, JsonPointer, Module, ReleaseFileName, Report, Rule, Version,
};
use std::path::Path;

fn name(text: &str) -> ReleaseFileName {
    ReleaseFileName::new(text).expect("an invented non-empty file name")
}

fn version(text: &str) -> Version {
    Version::parse(text).expect("an invented valid version")
}

fn example_report() -> Report {
    Report::new(
        Some(Deliverer::Module(Module::Menura)),
        Some(version("1.2.0")),
        Some(DeliveryContract::V1_0),
        vec![
            Finding::at(
                Code::SheetInvalid,
                Rule::DLV_6_6,
                name("menura-1.2.0-release.json"),
                JsonPointer::from_tokens(&["configuration", "bindings", "0"]),
            ),
            Finding::new(
                Code::ChecksumMismatch,
                Rule::DLV_4_1,
                name("menura-1.2.0-linux-x86-64.tar.gz"),
            ),
        ],
    )
}

fn files(report: &Report) -> Vec<&str> {
    report.findings().iter().map(Finding::file).collect()
}

fn rules(report: &Report) -> Vec<&str> {
    report
        .findings()
        .iter()
        .map(|finding| finding.rule().as_str())
        .collect()
}

#[test]
fn dlv_14_5_the_report_matches_the_example_of_the_contract() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/contracts/examples/delivery-report-1/findings.json");
    let text = std::fs::read_to_string(path).expect("the example report is readable");
    // A checkout may turn the line ends of the example into CRLF (Windows); the contract's
    // example has LF line ends, and test case 3 checks the bytes without reading a file.
    let expected = text.replace("\r\n", "\n");
    assert_eq!(example_report().to_json(), expected);
}

#[test]
fn dlv_14_5_the_keys_are_in_the_order_of_the_contract() {
    let json = example_report().to_json();
    let keys = ["\"module\"", "\"version\"", "\"delivery_contract\"", "\"findings\""];
    let positions: Vec<usize> = keys
        .iter()
        .map(|key| json.find(key).expect("every top-level key is present"))
        .collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    let finding = &json[json.find("\"code\": \"ORN_DLV_SHEET_INVALID\"").expect("the finding")..];
    let finding_keys = ["\"code\"", "\"rule\"", "\"file\"", "\"location\""];
    let positions: Vec<usize> = finding_keys
        .iter()
        .map(|key| finding.find(key).expect("every key of the finding is present"))
        .collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn dlv_14_5_an_absent_location_is_left_out() {
    let report = Report::new(
        Some(Deliverer::Module(Module::Ceyx)),
        Some(version("0.3.0")),
        Some(DeliveryContract::V1_0),
        vec![Finding::new(
            Code::FileMissing,
            Rule::DLV_5_4,
            name("ceyx-0.3.0.cdx.json"),
        )],
    );
    assert!(!report.to_json().contains("location"));
}

#[test]
fn dlv_14_5_a_report_without_findings_has_an_empty_list() {
    let report = Report::new(
        Some(Deliverer::Module(Module::Mergus)),
        Some(version("2.0.0-rc.1")),
        Some(DeliveryContract::V1_0),
        Vec::new(),
    );
    let expected = "{\n  \"module\": \"mergus\",\n  \"version\": \"2.0.0-rc.1\",\n  \
                    \"delivery_contract\": \"1.0\",\n  \"findings\": []\n}\n";
    assert_eq!(report.to_json(), expected);
}

#[test]
fn dlv_14_5_test_case_4_two_findings_in_two_files_are_sorted_by_file_then_rule() {
    let report = Report::new(
        Some(Deliverer::Module(Module::Accipiter)),
        Some(version("1.0.0")),
        Some(DeliveryContract::V1_0),
        vec![
            Finding::new(Code::FileUnlisted, Rule::DLV_5_4, name("b-file.txt")),
            Finding::new(Code::FileName, Rule::DLV_3_2, name("a-file.txt")),
            Finding::new(Code::FileMissing, Rule::DLV_5_4, name("a-file.txt")),
        ],
    );
    assert_eq!(files(&report), ["a-file.txt", "a-file.txt", "b-file.txt"]);
    assert_eq!(rules(&report), ["DLV-3.2", "DLV-5.4", "DLV-5.4"]);
}

#[test]
fn dlv_14_5_test_case_4b_a_missing_sheet_gives_null_values_and_the_expected_name() {
    let report = Report::new(
        None,
        None,
        None,
        vec![Finding::new(
            Code::SheetMissing,
            Rule::DLV_5_1,
            name("nucifraga-0.1.0-release.json"),
        )],
    );
    let expected = "{\n  \"module\": null,\n  \"version\": null,\n  \"delivery_contract\": null,\n  \
                    \"findings\": [\n    {\n      \"code\": \"ORN_DLV_SHEET_MISSING\",\n      \
                    \"rule\": \"DLV-5.1\",\n      \"file\": \"nucifraga-0.1.0-release.json\"\n    \
                    }\n  ]\n}\n";
    assert_eq!(report.to_json(), expected);
}

#[test]
fn dlv_14_5_test_case_4c_rules_of_one_file_are_in_byte_order() {
    let report = Report::new(
        Some(Deliverer::Module(Module::Menura)),
        Some(version("1.2.0")),
        Some(DeliveryContract::V1_0),
        vec![
            Finding::new(Code::FileMissing, Rule::DLV_5_4, name("menura-1.2.0-release.json")),
            Finding::new(Code::ContractUnknown, Rule::DLV_14_3, name("menura-1.2.0-release.json")),
        ],
    );
    assert_eq!(rules(&report), ["DLV-14.3", "DLV-5.4"]);
}

#[test]
fn dlv_14_5_a_finding_without_location_comes_before_those_with_one() {
    let file = name("menura-1.2.0-release.json");
    let rule = Rule::DLV_5_2;
    let report = Report::new(
        Some(Deliverer::Module(Module::Menura)),
        Some(version("1.2.0")),
        Some(DeliveryContract::V1_0),
        vec![
            Finding::at(Code::SheetInvalid, rule, file.clone(), JsonPointer::from_tokens(&["b"])),
            Finding::at(Code::SheetInvalid, rule, file.clone(), JsonPointer::from_tokens(&["a"])),
            Finding::new(Code::SheetInvalid, rule, file),
        ],
    );
    let locations: Vec<Option<&str>> = report
        .findings()
        .iter()
        .map(|finding| finding.location().map(JsonPointer::as_str))
        .collect();
    assert_eq!(locations, [None, Some("/a"), Some("/b")]);
}

#[test]
fn dlv_14_5_sorting_compares_bytes_not_letters() {
    let report = Report::new(
        Some(Deliverer::Module(Module::Ceyx)),
        Some(version("1.0.0")),
        Some(DeliveryContract::V1_0),
        vec![
            Finding::new(Code::FileUnlisted, Rule::DLV_5_4, name("a.txt")),
            Finding::new(Code::FileUnlisted, Rule::DLV_5_4, name("B.txt")),
        ],
    );
    assert_eq!(files(&report), ["B.txt", "a.txt"]);
}

#[test]
fn dlv_14_5_non_ascii_characters_are_not_escaped() {
    let report = Report::new(
        Some(Deliverer::Module(Module::Ceyx)),
        Some(version("1.0.0")),
        Some(DeliveryContract::V1_0),
        vec![Finding::new(Code::FileName, Rule::DLV_3_4, name("ñandú \"x\"\\.txt"))],
    );
    assert!(report.to_json().contains("\"ñandú \\\"x\\\"\\\\.txt\""));
}

#[test]
fn dlv_14_5_the_text_is_the_standard_json_of_the_report_with_one_final_newline() {
    let report = Report::new(
        Some(Deliverer::Module(Module::Nucifraga)),
        Some(version("0.1.0+build.7")),
        Some(DeliveryContract::V1_0),
        vec![Finding::at(
            Code::SheetInvalid,
            Rule::DLV_5_2,
            name("nucifraga-0.1.0+build.7-release.json"),
            JsonPointer::from_tokens(&["a/b", "c~d", "\u{1}\t"]),
        )],
    );
    let json = report.to_json();
    let mirror = ReportMirror {
        module: report.module().map(Deliverer::as_str),
        version: report.version().map(Version::as_str),
        delivery_contract: report.delivery_contract().map(DeliveryContract::as_str),
        findings: report.findings(),
    };
    let pretty = serde_json::to_string_pretty(&mirror).expect("a report serializes");
    assert_eq!(json, format!("{pretty}\n"));
    let value: serde_json::Value = serde_json::from_str(&json).expect("the report is JSON");
    assert_eq!(value["findings"][0]["location"], "/a~1b/c~0d/\u{1}\t");
}

/// The report with the keys in the order of the contract, for the standard serializer.
#[derive(serde::Serialize)]
struct ReportMirror<'report> {
    module: Option<&'static str>,
    version: Option<&'report str>,
    delivery_contract: Option<&'static str>,
    findings: &'report [Finding],
}

#[test]
fn dlv_14_5_only_versions_of_the_contract_form_are_accepted() {
    for valid in ["0.0.0", "1.2.3", "1.2.3-rc.1", "1.2.3+build.1", "10.20.30-a-b+c.d"] {
        assert!(Version::parse(valid).is_some(), "{valid}");
    }
    for invalid in [
        "", "1.2", "01.2.3", "1.02.3", "1.2.03", "1.2.3-", "1.2.3+", "v1.2.3", "1.2.3-é",
    ] {
        assert!(Version::parse(invalid).is_none(), "{invalid}");
    }
}

#[test]
fn dlv_14_5_module_names_are_the_names_of_the_contract() {
    let names: Vec<&str> = Module::ALL.iter().map(|module| module.as_str()).collect();
    assert_eq!(names, ["mergus", "menura", "accipiter", "ceyx", "nucifraga"]);
    assert_eq!(DeliveryContract::V1_0.as_str(), "1.0");
}

#[test]
fn dlv_14_16_ornis_delivers_its_own_release_under_its_own_name() {
    let names: Vec<&str> = Deliverer::ALL.iter().map(|deliverer| deliverer.as_str()).collect();
    assert_eq!(names, ["mergus", "menura", "accipiter", "ceyx", "nucifraga", "ornis"]);
    assert_eq!(Deliverer::parse("ornis"), Some(Deliverer::Ornis));
    assert_eq!(Deliverer::parse("ceyx"), Some(Deliverer::Module(Module::Ceyx)));
    assert_eq!(Deliverer::parse("Ornis"), None);
    let report = Report::new(
        Some(Deliverer::Ornis),
        Version::parse("0.1.0"),
        Some(DeliveryContract::V1_0),
        Vec::new(),
    );
    let expected = "{\n  \"module\": \"ornis\",\n  \"version\": \"0.1.0\",\n  \
                    \"delivery_contract\": \"1.0\",\n  \"findings\": []\n}\n";
    assert_eq!(report.to_json(), expected);
}

#[test]
fn dlv_14_6_test_case_3_the_same_findings_give_the_same_bytes() {
    let first = example_report().to_json();
    let mut findings = example_report().findings().to_vec();
    findings.reverse();
    let second = Report::new(
        Some(Deliverer::Module(Module::Menura)),
        Some(version("1.2.0")),
        Some(DeliveryContract::V1_0),
        findings,
    )
    .to_json();
    assert_eq!(first.as_bytes(), second.as_bytes());
    let expected = "{\n  \"module\": \"menura\",\n  \"version\": \"1.2.0\",\n  \
                    \"delivery_contract\": \"1.0\",\n  \"findings\": [\n    {\n      \
                    \"code\": \"ORN_DLV_CHECKSUM_MISMATCH\",\n      \"rule\": \"DLV-4.1\",\n      \
                    \"file\": \"menura-1.2.0-linux-x86-64.tar.gz\"\n    },\n    {\n      \
                    \"code\": \"ORN_DLV_SHEET_INVALID\",\n      \"rule\": \"DLV-6.6\",\n      \
                    \"file\": \"menura-1.2.0-release.json\",\n      \
                    \"location\": \"/configuration/bindings/0\"\n    }\n  ]\n}\n";
    assert_eq!(first, expected);
}

#[test]
fn dlv_14_6_the_report_holds_no_carriage_return_and_no_path_of_the_machine() {
    let json = example_report().to_json();
    assert!(!json.contains('\r'));
    assert!(!json.contains(env!("CARGO_MANIFEST_DIR")));
}

#[test]
fn dlv_14_5_the_schema_of_the_report_has_every_version_of_c6_this_check_knows() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/contracts/schemas/delivery-report-1.schema.json");
    let text = std::fs::read_to_string(path).expect("the schema of the report is readable");
    let schema: serde_json::Value = serde_json::from_str(&text).expect("the schema is JSON");
    let versions = &schema["properties"]["delivery_contract"]["oneOf"][0]["enum"];
    let known: Vec<&str> = DeliveryContract::ALL.iter().map(|contract| contract.as_str()).collect();
    assert_eq!(versions, &serde_json::json!(known));
    let report = Report::new(None, None, Some(DeliveryContract::V1_1), Vec::new());
    assert!(report.to_json().contains("\"delivery_contract\": \"1.1\""));
}

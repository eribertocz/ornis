//! Reading and validating the release sheet (DLV-5.1, DLV-5.2, DLV-5.5 to DLV-5.9, DLV-9.6,
//! DLV-14.3), with the test cases of `spec/delivery/release-sheet.md` that need only the sheet
//! and the test case 2 of `spec/delivery/check.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_findings::{Code, Deliverer, DeliveryContract, Module};
use ornis_release_files::Platform;
use ornis_release_sheet::{
    Argument, DeliveryKind, FileRole, Placeholder, ProgramRole, ReleaseVersion, SheetReader, VersionRange,
};
use ornis_test_fixtures::{Platform as FixturePlatform, Release};
use serde_json::json;
use support::{findings, invalid, plain, read, read_bytes};

/// `stop_seconds` of the published example `service.json`.
const STOP_SECONDS: u16 = 30;

const EXAMPLES: [&str; 2] = [
    include_str!("../../../spec/contracts/examples/release-sheet-1/service.json"),
    include_str!("../../../spec/contracts/examples/release-sheet-1/tool.json"),
];

#[test]
fn dlv_5_1_case_1_each_published_example_is_valid() {
    for example in EXAMPLES {
        assert!(read_bytes(example.as_bytes()).is_ok());
    }
}

#[test]
fn dlv_14_16_the_published_sheet_of_ornis_is_read_with_ornis_as_the_deliverer() {
    let example = include_str!("../../../spec/contracts/examples/release-sheet-1/ornis.json");
    let sheet = read_bytes(example.as_bytes()).expect("the sheet of ornis of DLV-14.16");
    assert_eq!(sheet.module(), Deliverer::Ornis);
    assert_eq!(sheet.kind(), DeliveryKind::Tool);
    assert!(sheet.accepts().is_empty());
}

#[test]
fn dlv_14_16_ornis_is_never_an_accepted_module() {
    let example = include_str!("../../../spec/contracts/examples/release-sheet-1/ornis.json");
    let mut sheet: serde_json::Value = serde_json::from_str(example).expect("JSON");
    sheet["accepts"] = json!([{"module": "ornis", "versions": ">=0.1.0", "contracts": []}]);
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    assert!(read_bytes(&bytes).is_err());
}

#[test]
fn dlv_5_1_the_fixture_sheets_are_valid() {
    assert!(read(Release::tool()).is_ok());
    assert!(read(Release::service().with_image(FixturePlatform::LinuxX64)).is_ok());
}

#[test]
fn dlv_5_1_a_byte_order_mark_is_refused() {
    let bytes = [b"\xef\xbb\xbf".as_slice(), EXAMPLES[1].as_bytes()].concat();
    assert_eq!(
        plain(read_bytes(&bytes).expect_err("a byte order mark")),
        [invalid("DLV-5.1", "")]
    );
}

#[test]
fn dlv_5_1_a_sheet_that_is_not_utf_8_or_not_json() {
    for bytes in [b"\xff\xfe{}".as_slice(), b"{\"module\": ".as_slice(), b"".as_slice()] {
        assert_eq!(
            plain(read_bytes(bytes).expect_err("not a sheet")),
            [invalid("DLV-5.1", "")]
        );
    }
}

#[test]
fn dlv_5_1_a_sheet_that_is_not_one_object() {
    assert_eq!(
        plain(read_bytes(b"[]").expect_err("an array")),
        [invalid("DLV-5.1", "")]
    );
}

#[test]
fn dlv_5_1_case_9_a_service_without_start_or_stop_seconds() {
    assert_eq!(
        findings(Release::service().without_sheet_value("/commands/start")),
        [invalid("DLV-5.1", "/commands")]
    );
    assert_eq!(
        findings(Release::service().without_sheet_value("/stop_seconds")),
        [invalid("DLV-5.1", "")]
    );
}

#[test]
fn dlv_5_1_case_11_backup_by_commands_without_the_backup_command() {
    assert_eq!(
        findings(Release::service().without_sheet_value("/commands/backup")),
        [invalid("DLV-5.1", "/commands")]
    );
}

#[test]
fn dlv_5_1_case_12_a_generated_secret_of_8_bytes() {
    let release = Release::service().with_sheet_value("/configuration/bindings/generated_secrets/0/bytes", json!(8));
    assert_eq!(
        findings(release),
        [invalid("DLV-5.1", "/configuration/bindings/generated_secrets/0/bytes")]
    );
}

#[test]
fn dlv_5_1_case_13_stop_seconds_of_301() {
    let release = Release::service().with_sheet_value("/stop_seconds", json!(301));
    assert_eq!(findings(release), [invalid("DLV-5.1", "/stop_seconds")]);
}

#[test]
fn dlv_5_1_a_key_of_the_wrong_type_is_found_at_its_place() {
    let release = Release::service().with_sheet_value("/configuration/bindings/listen_port", json!(8080));
    assert_eq!(
        findings(release),
        [invalid("DLV-5.1", "/configuration/bindings/listen_port")]
    );
}

#[test]
fn dlv_5_2_case_2_a_field_homepage() {
    let release = Release::tool().with_sheet_value("/homepage", json!("https://example.com"));
    assert_eq!(findings(release), [invalid("DLV-5.2", "/homepage")]);
}

#[test]
fn dlv_5_2_an_unknown_field_inside_the_configuration() {
    let release = Release::service().with_sheet_value("/configuration/bindings/extra", json!("x"));
    assert_eq!(findings(release), [invalid("DLV-5.2", "/configuration/bindings/extra")]);
}

#[test]
fn dlv_5_5_case_7_two_programs_with_the_role_main() {
    let release = Release::tool().with_sheet_value("/programs/1/role", json!("main"));
    assert_eq!(findings(release), [invalid("DLV-5.5", "/programs")]);
}

#[test]
fn dlv_5_5_no_program_with_the_role_main() {
    let release = Release::tool().with_sheet_value("/programs/0/role", json!("helper"));
    assert_eq!(findings(release), [invalid("DLV-5.5", "/programs")]);
}

#[test]
fn dlv_5_5_the_one_main_program() {
    let sheet = read(Release::service()).expect("a valid sheet");
    let main = sheet.main_program().expect("a main program");
    assert_eq!(main.name.as_str(), "accipiter");
    assert_eq!(sheet.programs()[1].role, ProgramRole::Helper);
}

#[test]
fn dlv_5_6_case_8_a_placeholder_that_is_not_a_whole_argument() {
    let release = Release::service().with_sheet_value("/commands/start", json!(["serve", "--config={configuration}"]));
    assert_eq!(findings(release), [invalid("DLV-5.6", "/commands/start/1")]);
}

#[test]
fn dlv_5_6_an_unknown_placeholder() {
    let release = Release::service().with_sheet_value("/commands/start/2", json!("{home}"));
    assert_eq!(findings(release), [invalid("DLV-5.6", "/commands/start/2")]);
}

#[test]
fn dlv_5_6_commands_are_typed_arguments() {
    let sheet = read(Release::service()).expect("a valid sheet");
    let start = sheet.commands().start.as_ref().expect("a start command");
    assert_eq!(
        start.0,
        [
            Argument::Text("serve".to_owned()),
            Argument::Text("--config".to_owned()),
            Argument::Placeholder(Placeholder::Configuration),
        ]
    );
}

#[test]
fn dlv_5_7_case_10_a_range_that_is_not_of_dlv_5_7() {
    let release = Release::service().with_sheet_value("/accepts/0/versions", json!("1.5"));
    assert_eq!(findings(release), [invalid("DLV-5.7", "/accepts/0/versions")]);
}

#[test]
fn dlv_5_7_a_version_with_a_leading_zero_is_not_a_full_version() {
    let release = Release::service().with_sheet_value("/upgrade/reads_state_from", json!(">=01.5.0"));
    assert_eq!(findings(release), [invalid("DLV-5.7", "/upgrade/reads_state_from")]);
}

#[test]
fn dlv_5_7_the_forms_of_a_range() {
    let range = VersionRange::parse(">=1.5.0, <2.0.0").expect("a range");
    assert_eq!(range.comparators().len(), 2);
    assert!(range.matches(ReleaseVersion::parse("1.9.3").expect("a version")));
    assert!(!range.matches(ReleaseVersion::parse("2.0.0").expect("a version")));
    for operator in ["=", ">=", "<=", ">", "<"] {
        assert!(VersionRange::parse(&format!("{operator}1.0.0")).is_some(), "{operator}");
    }
    for invalid in [
        "1.5",
        "1.5.0",
        ">= 1.5.0",
        ">=1.5.0,<2.0.0",
        ">=1.5.0,  <2.0.0",
        ">=1.5.0-rc.1",
        "~1.5.0",
        "",
        ">=1.5",
    ] {
        assert!(VersionRange::parse(invalid).is_none(), "{invalid}");
    }
}

#[test]
fn dlv_5_8_accepts_the_modules_and_contracts_this_release_talks_to() {
    let sheet = read(Release::service()).expect("a valid sheet");
    assert!(!sheet.accepts().is_empty());
    for accept in sheet.accepts() {
        assert_ne!(accept.module, Module::Accipiter);
        assert!(!accept.versions.comparators().is_empty());
        for contract in &accept.contracts {
            assert!(!contract.name.as_str().is_empty());
            assert!(!contract.versions.comparators().is_empty());
        }
    }
    let tool = read(Release::tool()).expect("a valid sheet");
    assert!(tool.accepts().is_empty());
    assert_eq!(tool.provides()[0].name.as_str(), "compiled-plan");
}

#[test]
fn dlv_5_8_a_contract_range_of_another_form() {
    let release = Release::service().with_sheet_value("/accepts/0/contracts/0/versions", json!("^1.0.0"));
    assert_eq!(
        findings(release),
        [invalid("DLV-5.7", "/accepts/0/contracts/0/versions")]
    );
}

#[test]
fn dlv_5_9_resources_are_a_minimum_in_mib() {
    let sheet = read(Release::tool()).expect("a valid sheet");
    assert_eq!(sheet.resources().memory_mib.get(), 128);
    assert_eq!(sheet.resources().disk_mib.get(), 200);
    let release = Release::tool().with_sheet_value("/resources/memory_mib", json!(0));
    assert_eq!(findings(release), [invalid("DLV-5.1", "/resources/memory_mib")]);
}

#[test]
fn dlv_9_6_case_14_two_places_without_a_configuration_key() {
    let release = Release::service()
        .with_sheet_value("/state/0/configuration_key", json!(null))
        .with_sheet_value("/state/0/places", json!(["directory"]))
        .with_sheet_value("/state/1/configuration_key", json!(null))
        .with_sheet_value("/state/1/places", json!(["directory"]));
    assert_eq!(
        findings(release),
        [
            invalid("DLV-9.6", "/state/0/configuration_key"),
            invalid("DLV-9.6", "/state/1/configuration_key"),
        ]
    );
}

#[test]
fn dlv_9_6_case_14_a_place_without_a_key_that_accepts_an_object_store() {
    let release = Release::service().with_sheet_value("/state/0/configuration_key", json!(null));
    assert_eq!(findings(release), [invalid("DLV-9.6", "/state/0/places")]);
}

#[test]
fn dlv_9_6_case_15_one_durable_directory_without_a_key_is_accepted() {
    let release = Release::service()
        .with_sheet_value("/state/0/configuration_key", json!(null))
        .with_sheet_value("/state/0/places", json!(["directory"]));
    let sheet = read(release).expect("a valid sheet");
    assert_eq!(sheet.state()[0].configuration_key, None);
}

#[test]
fn dlv_14_3_check_case_2_an_unknown_c6_version_is_the_only_finding() {
    let release = Release::tool()
        .with_sheet_value("/delivery_contract", json!("9.0"))
        .with_sheet_value("/homepage", json!("https://example.com"));
    assert_eq!(
        findings(release),
        [(Code::ContractUnknown, "DLV-14.3", "/delivery_contract".to_owned())]
    );
}

#[test]
fn dlv_1_11_dlv_14_3_any_version_but_1_1_is_only_unknown() {
    let unknown = [(Code::ContractUnknown, "DLV-14.3", "/delivery_contract".to_owned())];
    for version in ["1.0", "1.2", "0.9", "2.0", "9.0"] {
        let release = Release::tool().with_sheet_value("/delivery_contract", json!(version));
        assert_eq!(findings(release), unknown, "{version}");
        let more = Release::service()
            .with_sheet_value("/delivery_contract", json!(version))
            .with_sheet_value("/homepage", json!("https://example.com"));
        assert_eq!(findings(more), unknown, "{version}: nothing else is said");
    }
}

#[test]
fn dlv_1_11_case_14c_a_sheet_of_1_0_with_peer_places_and_without() {
    let places = json!([{"module": "mergus", "place": "published", "key": "mergus.catalog_url"}]);
    let without = Release::service().with_sheet_value("/delivery_contract", json!("1.0"));
    let with = without
        .clone()
        .with_sheet_value("/configuration/bindings/peer_places", places);
    for release in [without, with] {
        assert_eq!(
            findings(release),
            [(Code::ContractUnknown, "DLV-14.3", "/delivery_contract".to_owned())]
        );
    }
}

#[test]
fn dlv_14_3_a_delivery_contract_that_is_not_a_version_is_invalid() {
    let release = Release::tool().with_sheet_value("/delivery_contract", json!("one"));
    assert_eq!(findings(release), [invalid("DLV-5.1", "/delivery_contract")]);
    let release = Release::tool().without_sheet_value("/delivery_contract");
    assert_eq!(findings(release), [invalid("DLV-5.1", "")]);
}

#[test]
fn dlv_5_1_the_typed_sheet() {
    let sheet = read(Release::service().with_image(FixturePlatform::LinuxX64)).expect("a valid sheet");
    assert_eq!(sheet.delivery_contract(), DeliveryContract::V1_1);
    assert_eq!(sheet.module(), Deliverer::Module(Module::Accipiter));
    assert_eq!(sheet.version().as_str(), "0.9.0");
    assert_eq!(sheet.kind(), DeliveryKind::Service);
    assert_eq!(sheet.source().tag.as_str(), "v0.9.0");
    assert_eq!(
        sheet.platforms(),
        [
            Platform::LinuxX64,
            Platform::MacosX64,
            Platform::MacosArm64,
            Platform::WindowsX64
        ]
    );
    assert_eq!(sheet.stop_seconds().map(|seconds| seconds.get()), Some(STOP_SECONDS));
    let image = sheet
        .files()
        .iter()
        .find_map(|file| match &file.role {
            FileRole::Image(details) => Some(details),
            FileRole::Archive | FileRole::BillOfMaterials => None,
        })
        .expect("an image");
    assert_eq!(image.program_path.as_str(), "/usr/local/bin/accipiter");
    let configuration = sheet.configuration().expect("a configuration");
    assert_eq!(configuration.bindings.peers[0].module, Module::Accipiter);
    assert_eq!(configuration.bindings.peers[0].key.as_str(), "accipiter.url");
}

#[test]
fn dlv_5_1_the_reader_compiles_its_embedded_schema() {
    assert!(SheetReader::new().is_ok());
}

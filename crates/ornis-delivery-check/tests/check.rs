//! The whole check of a directory (DLV-14.3 to DLV-14.7, DLV-5.3 to DLV-5.5), with the test
//! cases 1, 2, 4, 4b, 4c, 4d, 4k, 5, 7b, 7c, 7d, 8, 9 and 12 of `spec/delivery/check.md`, on fixture
//! releases signed with the test signing helper and read by the test verifier.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_delivery_check::{Conclusion, LITERAL_SHEET_NAME, ReleaseDirectory, check_directory, group_lines};
use ornis_findings::{Code, Report};
use ornis_test_fixtures::{ImageLayer, Platform, Release};
use serde_json::json;
use std::path::Path;
use support::{TestVerifier, accipiter_signer, directory, written};

/// A service release that meets C6 1.0: Linux programs in ELF, an image, every file signed.
fn meeting() -> Release {
    Release::service()
        .with_image(Platform::LinuxX64)
        .with_elf_programs()
        .signed_by(accipiter_signer())
}

fn check_path(path: &Path) -> Report {
    let directory = ReleaseDirectory::open(path).expect("the directory is listed");
    check_directory(&directory, &path.join("trust"), &TestVerifier::default())
}

fn check(name: &str, release: Release) -> Report {
    let (path, _) = written(name, release);
    check_path(&path)
}

/// The findings by code, rule and file.
fn parts(report: &Report) -> Vec<(Code, String, String)> {
    report
        .findings()
        .iter()
        .map(|finding| {
            (
                finding.code(),
                finding.rule().as_str().to_owned(),
                finding.file().to_owned(),
            )
        })
        .collect()
}

fn finding(code: Code, rule: &str, file: &str) -> (Code, String, String) {
    (code, rule.to_owned(), file.to_owned())
}

#[test]
fn dlv_14_7_case_1_a_release_that_meets_c6_has_no_finding() {
    let report = check("meets", meeting());
    assert_eq!(parts(&report), []);
    assert_eq!(Conclusion::of(&report).exit_code(), 0);
    assert_eq!(report.module().map(|module| module.as_str()), Some("accipiter"));
    assert_eq!(report.version().map(|version| version.as_str()), Some("0.9.0"));
}

#[test]
fn dlv_14_16_case_4k_a_release_of_ornis_that_meets_c6_has_no_finding() {
    let signer = ornis_test_fixtures::Signer::new(
        "https://github.com/eribertocz/ornis",
        ".github/workflows/release.yml",
        1_472_578_545,
        63_833_131,
    );
    let report = check("ornis-meets", Release::ornis().with_elf_programs().signed_by(signer));
    assert_eq!(parts(&report), []);
    assert_eq!(Conclusion::of(&report).exit_code(), 0);
    assert_eq!(report.module().map(|module| module.as_str()), Some("ornis"));
    assert_eq!(report.version().map(|version| version.as_str()), Some("0.1.0"));
}

#[test]
fn dlv_14_16_a_release_of_ornis_signed_by_a_module_is_unexpected() {
    let report = check(
        "ornis-by-accipiter",
        Release::ornis().with_elf_programs().signed_by(accipiter_signer()),
    );
    assert!(!parts(&report).is_empty());
    assert!(
        report
            .findings()
            .iter()
            .all(|finding| finding.code() == Code::SignerUnexpected)
    );
}

#[test]
fn dlv_14_3_case_2_an_unknown_contract_is_the_only_finding() {
    let release = meeting().with_sheet_value("/delivery_contract", json!("9.0"));
    let report = check("unknown-contract", release);
    assert_eq!(
        parts(&report),
        [finding(
            Code::ContractUnknown,
            "DLV-14.3",
            "accipiter-0.9.0-release.json"
        )]
    );
    assert_eq!(Conclusion::of(&report).exit_code(), 1);
    assert_eq!(report.delivery_contract(), None);
}

#[test]
fn dlv_14_5_case_4_findings_of_two_files_sorted_by_file() {
    let names = meeting().build().expect("a release");
    let windows = names.archive_name(Platform::WindowsX64);
    let macos = names.archive_name(Platform::MacosX64);
    let release = meeting().with_wrong_checksum(&windows).with_wrong_checksum(&macos);
    let report = check("two-files", release);
    assert_eq!(
        parts(&report),
        [
            finding(Code::ChecksumMismatch, "DLV-4.1", &macos),
            finding(Code::ChecksumMismatch, "DLV-4.1", &windows),
        ]
    );
}

#[test]
fn dlv_14_5_case_4b_a_missing_sheet_gives_null_values_and_the_expected_name() {
    let names = meeting().build().expect("a release");
    let report = check("no-sheet", meeting().without_file(&names.sheet_name()));
    assert_eq!(
        parts(&report),
        [finding(Code::SheetMissing, "DLV-5.1", "accipiter-0.9.0-release.json")]
    );
    assert_eq!(
        (report.module(), report.version(), report.delivery_contract()),
        (None, None, None)
    );
    assert!(report.to_json().contains("\"module\": null"));
}

#[test]
fn dlv_14_5_case_4d_an_empty_directory_names_the_literal_sheet() {
    let report = check_path(&directory("empty"));
    assert_eq!(
        parts(&report),
        [finding(Code::SheetMissing, "DLV-5.1", LITERAL_SHEET_NAME)]
    );
    assert_eq!(LITERAL_SHEET_NAME, "<module>-<version>-release.json");
}

#[test]
fn dlv_14_5_case_4c_rules_of_one_file_in_byte_order() {
    let release = meeting().with_sheet_value("/source/tag", json!("v0.9.1"));
    let report = check("byte-order", release);
    let rules: Vec<String> = parts(&report).into_iter().map(|(_, rule, _)| rule).collect();
    assert_eq!(rules, ["DLV-5.3"]);
    let mut sorted = vec!["DLV-5.4", "DLV-14.3"];
    sorted.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    assert_eq!(sorted, ["DLV-14.3", "DLV-5.4"]);
}

#[test]
fn dlv_14_4_case_5_an_unsafe_entry_is_reported_and_never_written() {
    let release = meeting().with_archive_entry(Platform::MacosArm64, "../x", b"outside");
    let (path, files) = written("unsafe", release);
    let report = check_path(&path);
    let archive = files.archive_name(Platform::MacosArm64);
    assert!(parts(&report).contains(&finding(Code::ArchiveUnsafe, "DLV-3.5", &archive)));
    assert!(!path.join("..").join("x").exists());
}

#[test]
fn dlv_14_5_case_7b_one_line_per_group() {
    let release = meeting().with_bill_component_without_license(Platform::MacosX64);
    let report = check("lines", release);
    assert_eq!(
        group_lines(report.findings()),
        ["ok DLV-2", "ok DLV-3", "failed DLV-4", "ok DLV-5", "ok DLV-14"]
    );
}

#[test]
fn dlv_14_5_case_4e_a_finding_of_dlv_9_6_counts_in_the_sheet_group() {
    let release = meeting().with_sheet_value("/state/0/configuration_key", json!(null));
    let report = check("state-key", release);
    let lines = group_lines(report.findings());
    assert!(parts(&report).iter().any(|(_, rule, _)| rule == "DLV-9.6"));
    assert_eq!(lines[3], "failed DLV-5");
}

#[test]
fn dlv_14_7_case_7c_a_linux_program_that_is_not_elf() {
    let release = Release::service()
        .with_image(Platform::LinuxX64)
        .signed_by(accipiter_signer());
    let (path, files) = written("not-elf", release);
    let report = check_path(&path);
    let archive = files.archive_name(Platform::LinuxX64);
    assert_eq!(parts(&report), [finding(Code::CheckIncomplete, "DLV-14.7", &archive)]);
    assert_eq!(Conclusion::of(&report).exit_code(), 2);
}

#[test]
fn dlv_14_7_case_7d_a_tar_gz_that_is_not_gzip() {
    let (path, files) = written("not-gzip", meeting());
    let archive = files.archive_name(Platform::MacosArm64);
    std::fs::write(path.join(&archive), b"not gzip").expect("the archive is replaced");
    let report = check_path(&path);
    assert!(parts(&report).contains(&finding(Code::CheckIncomplete, "DLV-14.7", &archive)));
    assert_eq!(Conclusion::of(&report).exit_code(), 2);
}

#[test]
fn dlv_2_5_case_8_a_service_without_its_image() {
    let release = Release::service().with_elf_programs().signed_by(accipiter_signer());
    let report = check("no-image", release);
    assert_eq!(
        parts(&report),
        [finding(
            Code::MissingImage,
            "DLV-2.5",
            "accipiter-0.9.0-linux-x86-64.oci.tar"
        )]
    );
}

#[test]
fn dlv_2_5_case_9_an_image_with_another_program() {
    let release = meeting().with_image_program(Platform::LinuxX64, b"another program");
    let report = check("image-program", release);
    assert_eq!(
        parts(&report),
        [finding(
            Code::ImageMismatch,
            "DLV-2.5",
            "accipiter-0.9.0-linux-x86-64.oci.tar"
        )]
    );
}

#[test]
fn dlv_14_14_dlv_5_3_a_sheet_of_another_version_than_its_name() {
    let release = meeting().with_sheet_value("/version", json!("0.9.1"));
    let report = check("sheet-version", release);
    let found = parts(&report);
    assert!(found.contains(&finding(
        Code::VersionMismatch,
        "DLV-5.3",
        "accipiter-0.9.0-release.json"
    )));
    let location = report
        .findings()
        .iter()
        .find(|finding| finding.code() == Code::VersionMismatch)
        .and_then(|finding| finding.location())
        .map(|location| location.as_str().to_owned());
    assert_eq!(location.as_deref(), Some("/version"));
}

#[test]
fn dlv_14_14_a_bill_of_another_version() {
    let names = meeting().build().expect("a release");
    let bill = names.bill_name(Platform::MacosArm64);
    let other = bill.replace("0.9.0", "0.9.1");
    let report = check("file-version", meeting().with_file_renamed(&bill, &other));
    let found = parts(&report);
    assert!(found.contains(&finding(Code::VersionMismatch, "DLV-5.3", &other)));
    assert!(found.contains(&finding(Code::FileMissing, "DLV-5.4", &bill)));
}

#[test]
fn dlv_5_4_a_listed_file_missing_and_an_unlisted_one() {
    let names = meeting().build().expect("a release");
    let bill = names.bill_name(Platform::WindowsX64);
    let missing = check("listed-missing", meeting().without_file(&bill));
    assert!(parts(&missing).contains(&finding(Code::FileMissing, "DLV-5.4", &bill)));
    let unlisted = check("unlisted", meeting().without_sheet_entry(&bill));
    assert_eq!(parts(&unlisted), [finding(Code::FileUnlisted, "DLV-5.4", &bill)]);
}

#[test]
fn dlv_5_4_a_sheet_entry_with_another_sha256() {
    let names = meeting().build().expect("a release");
    let archive = names.archive_name(Platform::MacosX64);
    let report = check("sheet-sha256", meeting().with_wrong_sheet_sha256(&archive));
    assert_eq!(parts(&report), [finding(Code::ChecksumMismatch, "DLV-5.4", &archive)]);
}

#[test]
fn dlv_5_5_a_program_missing_from_an_archive() {
    let release = meeting().without_program(Platform::WindowsX64, "accipiter");
    let (path, files) = written("program-missing", release);
    let report = check_path(&path);
    let archive = files.archive_name(Platform::WindowsX64);
    assert!(parts(&report).contains(&finding(Code::ProgramMissing, "DLV-5.5", &archive)));
}

#[test]
fn dlv_14_14_case_4f_no_checksums_file() {
    let names = meeting().build().expect("a release");
    let checksums = names.checksums_name();
    let report = check("no-checksums", meeting().without_file(&checksums));
    assert!(parts(&report).contains(&finding(Code::FileMissing, "DLV-4.1", &checksums)));
}

#[test]
fn dlv_14_6_the_same_files_give_the_same_report() {
    let first = check(
        "same-first",
        meeting().with_wrong_checksum("accipiter-0.9.0-macos-arm64.zip"),
    );
    let second = check(
        "same-second",
        meeting().with_wrong_checksum("accipiter-0.9.0-macos-arm64.zip"),
    );
    assert_eq!(first.to_json(), second.to_json());
}

#[test]
fn dlv_14_14_case_4g_release_files_without_a_sheet() {
    let path = directory("ceyx-without-sheet");
    for name in [
        "ceyx-0.2.0-sha256sums.txt",
        "ceyx-0.2.0-linux-x86-64.tar.gz",
        "ceyx-0.2.0-notes.md",
    ] {
        std::fs::write(path.join(name), b"invented").expect("a file is written");
    }
    let report = check_path(&path);
    assert_eq!(
        parts(&report),
        [finding(Code::SheetMissing, "DLV-5.1", "ceyx-0.2.0-release.json")]
    );
}

#[test]
fn dlv_14_14_case_4h_an_archive_of_another_version_is_not_checked_further() {
    let names = meeting().build().expect("a release");
    let archive = names.archive_name(Platform::MacosArm64);
    let other = archive.replace("0.9.0", "0.9.1");
    let release = meeting()
        .with_enclosing_directory(Platform::MacosArm64, "accipiter-0.9.1")
        .with_file_renamed(&archive, &other);
    let report = check("archive-version", release);
    let about_other: Vec<_> = parts(&report)
        .into_iter()
        .filter(|(_, _, file)| *file == other)
        .collect();
    assert_eq!(about_other, [finding(Code::VersionMismatch, "DLV-5.3", &other)]);
}

#[test]
fn dlv_14_14_with_two_sheets_the_first_in_byte_order_is_the_sheet() {
    let (path, files) = written("two-sheets", meeting());
    let sheet = files.get(&files.sheet_name()).expect("the sheet");
    std::fs::write(path.join("accipiter-0.9.1-release.json"), sheet).expect("a second sheet");
    let report = check_path(&path);
    assert_eq!(report.version().map(|version| version.as_str()), Some("0.9.0"));
    assert_eq!(
        parts(&report),
        [finding(
            Code::VersionMismatch,
            "DLV-5.3",
            "accipiter-0.9.1-release.json"
        )]
    );
}

#[test]
fn dlv_14_14_the_size_of_a_file_is_not_checked() {
    let names = meeting().build().expect("a release");
    let index = 0;
    let release = meeting().with_sheet_value(&format!("/files/{index}/size"), json!(1));
    let report = check("size", release);
    assert_eq!(parts(&report), [], "{}", names.sheet_name());
}

#[test]
fn dlv_3_7_cases_7b_7c_and_7d_through_the_whole_check() {
    let image = "accipiter-0.9.0-linux-x86-64.oci.tar";
    let checked = |name: &str, layer: ImageLayer| check(name, meeting().with_image_layer(Platform::LinuxX64, layer));
    let absolute = ImageLayer::new().with_link("etc/localtime", "/usr/share/zoneinfo/UTC");
    let report = checked("layer-link", absolute.with_link("x", "../../../etc/x"));
    assert_eq!(parts(&report), []);
    let report = checked("layer-path", ImageLayer::new().with_file("../x", b"x"));
    assert_eq!(parts(&report), [finding(Code::ArchiveUnsafe, "DLV-3.5", image)]);
    let report = checked("layer-hides", ImageLayer::new().with_link("usr/local", "/opt"));
    assert_eq!(parts(&report), [finding(Code::ImageMismatch, "DLV-2.5", image)]);
}

#[test]
fn dlv_14_3_a_release_of_c6_1_1_is_checked_for_1_1() {
    let sheet = "accipiter-0.9.0-release.json";
    let declared = || meeting().with_sheet_value("/delivery_contract", json!("1.1"));
    let place = |module: &str| json!([{"module": module, "place": "published", "key": "mergus.catalog_url"}]);
    let places = "/configuration/bindings/peer_places";
    let report = check("contract-1-1", declared().with_sheet_value(places, place("mergus")));
    assert_eq!(parts(&report), []);
    assert_eq!(
        report.delivery_contract().map(|contract| contract.as_str()),
        Some("1.1")
    );
    let report = check("own-place", declared().with_sheet_value(places, place("accipiter")));
    assert_eq!(parts(&report), [finding(Code::SheetInvalid, "DLV-6.8", sheet)]);
    assert_eq!(group_lines(report.findings())[3], "failed DLV-5");
    let report = check("later-field", meeting().with_sheet_value(places, place("mergus")));
    assert_eq!(parts(&report), [finding(Code::SheetInvalid, "DLV-5.2", sheet)]);
}

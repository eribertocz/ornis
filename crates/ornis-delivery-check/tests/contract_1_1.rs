//! A release of C6 1.1 gives byte for byte the output that was recorded (DLV-14.6): the lines, the exit
//! code and the report of fixture releases made from the published examples, right and broken, against
//! `golden/contract-1-1.txt`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_delivery_check::{Conclusion, ReleaseDirectory, check_directory, group_lines};
use ornis_test_fixtures::{Platform, Release, Signer};
use serde_json::{Value, json};
use std::path::Path;
use support::{TestVerifier, accipiter_signer, written};

const GOLDEN: &str = include_str!("golden/contract-1-1.txt");
const LINUX: Platform = Platform::LinuxX64;
const LINUX_ARCHIVE: &str = "accipiter-0.9.0-linux-x86-64.tar.gz";

/// A service release that meets C6 1.1.
fn service() -> Release {
    Release::service()
        .with_image(LINUX)
        .with_elf_programs()
        .signed_by(accipiter_signer())
}

fn ornis() -> Release {
    let signer = Signer::new(
        "https://github.com/eribertocz/ornis",
        ".github/workflows/release.yml",
        1_472_578_545,
        63_833_131,
    );
    Release::ornis().with_elf_programs().signed_by(signer)
}

/// The service release with one value of its sheet changed.
fn sheet(pointer: &str, value: Value) -> Release {
    service().with_sheet_value(pointer, value)
}

/// The releases that meet the contract, or break something other than the sheet.
fn releases() -> Vec<(&'static str, Release)> {
    vec![
        ("service", service()),
        ("tool", Release::tool().with_elf_programs()),
        ("ornis", ornis()),
        (
            "arm64",
            service()
                .with_platform(Platform::LinuxArm64)
                .with_image(Platform::LinuxArm64),
        ),
        (
            "no-image",
            Release::service().with_elf_programs().signed_by(accipiter_signer()),
        ),
        ("no-windows", service().without_platform(Platform::WindowsX64)),
        ("image-program", service().with_image_program(LINUX, b"another")),
        ("image-root", service().with_image_user(LINUX, "0:0")),
        (
            "archive-dot-dot",
            service().with_archive_entry(LINUX, "../etc/passwd", b"x"),
        ),
        (
            "archive-link",
            service().with_archive_link(LINUX, "usr-bin", "/usr/bin"),
        ),
        ("archive-no-license", service().without_license(LINUX)),
        ("archive-no-program", service().without_program(LINUX, "accipiter")),
        ("checksum", service().with_wrong_checksum(LINUX_ARCHIVE)),
        ("sheet-sha256", service().with_wrong_sheet_sha256(LINUX_ARCHIVE)),
        ("unlisted", service().without_sheet_entry(LINUX_ARCHIVE)),
        ("missing", service().without_file(LINUX_ARCHIVE)),
        ("unsigned", service().without_signature(LINUX_ARCHIVE)),
        ("bill", service().with_bill_spec_version(LINUX, "1.4")),
    ]
}

/// The releases whose sheet breaks a rule.
fn sheets() -> Vec<(&'static str, Release)> {
    let two_directories = service()
        .with_sheet_value("/state/0/configuration_key", json!(null))
        .with_sheet_value("/state/0/places", json!(["directory"]))
        .with_sheet_value("/state/1/configuration_key", json!(null))
        .with_sheet_value("/state/1/places", json!(["directory"]));
    vec![
        ("unknown-field", sheet("/homepage", json!("https://example.com"))),
        ("unknown-binding", sheet("/configuration/bindings/extra", json!("x"))),
        (
            "unknown-issuer-key",
            sheet("/configuration/bindings/issuer_keys/extra", json!("x")),
        ),
        ("unknown-backup-field", sheet("/backup/extra", json!("x"))),
        ("version", sheet("/version", json!("0.8.0"))),
        ("two-mains", sheet("/programs/1/role", json!("main"))),
        (
            "placeholder",
            sheet("/commands/start", json!(["serve", "--config={configuration}"])),
        ),
        ("range", sheet("/accepts/0/versions", json!("1.5"))),
        ("no-start", service().without_sheet_value("/commands/start")),
        ("no-backup-command", service().without_sheet_value("/commands/backup")),
        ("stop-seconds", sheet("/stop_seconds", json!(301))),
        ("backup-method", sheet("/backup/method", json!("other"))),
        ("two-directories", two_directories),
        ("unknown-contract", sheet("/delivery_contract", json!("9.0"))),
        ("earlier-contract", sheet("/delivery_contract", json!("1.0"))),
        ("contract-not-a-version", sheet("/delivery_contract", json!("one"))),
        ("contract-absent", service().without_sheet_value("/delivery_contract")),
        ("not-json", service().with_sheet_bytes(b"{")),
    ]
}

/// What the check gives for a release: its lines, its exit code and its report.
fn output(name: &str, release: Release) -> String {
    let (path, _) = written(&format!("contract-1-1-{name}"), release);
    let directory = ReleaseDirectory::open(&path).expect("the directory is listed");
    let trust: &Path = &path.join("trust");
    let report = check_directory(&directory, trust, &TestVerifier::default());
    format!(
        "== {name}\n{}\nexit {}\n{}",
        group_lines(report.findings()).join("\n"),
        Conclusion::of(&report).exit_code(),
        report.to_json()
    )
}

#[test]
fn dlv_14_6_a_release_gives_the_bytes_that_were_recorded() {
    let actual: String = releases()
        .into_iter()
        .chain(sheets())
        .map(|(name, release)| output(name, release))
        .collect();
    let recorded = Path::new(env!("CARGO_TARGET_TMPDIR")).join("contract-1-1.txt");
    std::fs::write(&recorded, &actual).expect("the output is written");
    for (actual, golden) in actual.split("== ").zip(GOLDEN.split("== ")) {
        assert_eq!(actual, golden);
    }
    assert_eq!(actual, GOLDEN);
}

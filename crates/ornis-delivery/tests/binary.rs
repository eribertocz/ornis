//! The program `ornis-delivery` run as a person or a workflow runs it: its standard output, its
//! standard error, its report and its exit code (DLV-14.5 to DLV-14.7, TEC-5.4, ENG-1.15), with
//! the test case 3 of `spec/delivery/check.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_test_fixtures::{Platform, Release, Signer};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A value that stands for a secret of the environment of a run.
const INVENTED_SECRET: &str = "invented-secret-4f1c9a";

fn scratch(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("a directory");
    path
}

/// The fixture of case 3: a signed service release with an image.
fn written_fixture(name: &str) -> PathBuf {
    let files = Release::service()
        .with_image(Platform::LinuxX64)
        .with_elf_programs()
        .signed_by(Signer::new(
            "https://github.com/eribertocz/accipiter",
            ".github/workflows/release.yml",
            1_472_577_652,
            63_833_131,
        ))
        .build()
        .expect("a fixture release");
    let directory = scratch(name);
    files.write_to(&directory).expect("the files are written");
    directory
}

fn ornis_delivery(arguments: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ornis-delivery"))
        .args(arguments)
        .env("GITHUB_TOKEN", INVENTED_SECRET)
        .env("ORNIS_INVENTED_PASSWORD", INVENTED_SECRET)
        .output()
        .expect("the program runs")
}

/// Checks the fixture and gives the output and the report.
fn checked(name: &str) -> (Output, String) {
    let directory = written_fixture(name);
    let report = scratch(&format!("{name}-report")).join("report.json");
    let output = ornis_delivery(&[
        "check".as_ref(),
        directory.as_os_str(),
        "--report".as_ref(),
        report.as_os_str(),
    ]);
    let text = std::fs::read_to_string(&report).expect("the report is written");
    (output, text)
}

/// The three synopses of DLV-14.13, each on its line.
const SYNOPSES: &str = "ornis-delivery check <directory> [--report <file>]\n\
                        ornis-delivery check --release <module> <version> [--report <file>]\n\
                        ornis-delivery --version\n";

#[test]
fn dlv_14_13_case_4i_an_unknown_option() {
    let report = scratch("unknown-option").join("report.json");
    let output = ornis_delivery(&[
        "check".as_ref(),
        "releases".as_ref(),
        "--verbose".as_ref(),
        "--report".as_ref(),
        report.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(String::from_utf8(output.stderr).expect("UTF-8"), SYNOPSES);
    assert!(!report.exists(), "no report");
}

#[test]
fn dlv_14_16_case_4j_the_version_of_the_program() {
    let output = ornis_delivery(&["--version".as_ref()]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8"),
        format!("ornis-delivery {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn dlv_14_16_version_with_another_argument_is_invalid() {
    for arguments in [["--version", "check"], ["check", "--version"]] {
        let arguments: Vec<&std::ffi::OsStr> = arguments.iter().map(|argument| argument.as_ref()).collect();
        let output = ornis_delivery(&arguments);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert_eq!(String::from_utf8(output.stderr).expect("UTF-8"), SYNOPSES);
    }
}

#[test]
fn dlv_14_13_an_unknown_module_and_an_invalid_version() {
    for arguments in [
        ["check", "--release", "unknown", "0.2.0"],
        ["check", "--release", "ceyx", "0.2"],
    ] {
        let arguments: Vec<&std::ffi::OsStr> = arguments.iter().map(|argument| argument.as_ref()).collect();
        let output = ornis_delivery(&arguments);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert_eq!(String::from_utf8(output.stderr).expect("UTF-8"), SYNOPSES);
    }
}

#[test]
fn dlv_14_13_a_report_that_cannot_be_written_exits_2_after_the_lines() {
    let directory = written_fixture("unwritable");
    let report = scratch("unwritable-report").join("absent").join("report.json");
    let output = ornis_delivery(&[
        "check".as_ref(),
        directory.as_os_str(),
        "--report".as_ref(),
        report.as_os_str(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        output
            .stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .count(),
        5
    );
}

#[test]
fn tec_5_4_a_program_built_without_the_sha256_of_its_verifier_exits_2() {
    let (output, report) = checked("unverified");
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8"),
        "ok DLV-2\nok DLV-3\nok DLV-4\nok DLV-5\nfailed DLV-14\n"
    );
    assert!(report.contains("\"code\": \"ORN_DLV_CHECK_INCOMPLETE\""));
    assert!(!report.contains("ORN_DLV_SIGNATURE"));
}

#[test]
fn eng_1_15_no_secret_reaches_the_output_or_the_report() {
    let (output, report) = checked("secrets");
    for text in [&output.stdout, &output.stderr, report.as_bytes()] {
        let text = String::from_utf8_lossy(text);
        assert!(!text.contains(INVENTED_SECRET));
    }
}

#[test]
fn dlv_14_6_case_3_the_report_holds_no_path_of_the_machine() {
    let (_, report) = checked("case-3");
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    assert!(!report.contains(directory.to_string_lossy().as_ref()));
    assert!(!report.contains(env!("CARGO_MANIFEST_DIR")));
    let (_, again) = checked("case-3-again");
    assert_eq!(report, again);
    // CI copies the report of each platform and compares them byte for byte (case 3).
    if let Some(copy) = std::env::var_os("ORNIS_CASE_3_REPORT") {
        std::fs::write(copy, &report).expect("the copy of the report is written");
    }
}

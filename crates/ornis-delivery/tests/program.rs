//! The program `ornis-delivery` as a library: its arguments, `check <directory>` without any
//! connection, and `check --release` against an invented GitHub (DLV-14.2, DLV-14.5, DLV-14.7,
//! TEC-5.4, ENG-1.14), with the test cases 6, 6b and 7 of `spec/delivery/check.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_delivery::arguments::{Command, InvalidArguments, Source, parse};
use ornis_delivery::https::AGENT;
use ornis_delivery::run::{Context, download_directory, report_of, run};
use ornis_delivery::sigstore::{Unavailable, expected_sha256, located};
use ornis_delivery::transport::{Answer, Transport, TransportError, is_allowed, path_segment};
use ornis_findings::{Code, Deliverer, Module, Report, Version};
use ornis_sigstore::{Request, Sha256, SignerPolicy, Verdict, Verifier};
use ornis_test_fixtures::{Platform, Release, ReleaseFiles, Signer};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// A verifier that accepts every bundle, so that only the other groups give findings.
struct Accepting;

impl Verifier for Accepting {
    fn verify(&self, _: &Request, _: &SignerPolicy) -> Verdict {
        Verdict::Verified
    }
}

/// An invented GitHub: answers from a table of addresses, and keeps every address asked.
#[derive(Default)]
struct InventedGithub {
    answers: BTreeMap<String, (u16, Option<String>, Vec<u8>)>,
    asked: RefCell<Vec<String>>,
}

impl Transport for InventedGithub {
    fn get(&self, url: &str, body: &mut dyn Write) -> Result<Answer, TransportError> {
        self.asked.borrow_mut().push(url.to_owned());
        if !is_allowed(url) {
            return Err(TransportError::NotAllowed);
        }
        let (status, location, content) = self.answers.get(url).ok_or(TransportError::Failed)?;
        if *status == 200 {
            body.write_all(content).map_err(|_| TransportError::Failed)?;
        }
        Ok(Answer {
            status: *status,
            location: location.clone(),
        })
    }
}

const RELEASE: &str = "https://api.github.com/repos/eribertocz/accipiter/releases/tags/v0.9.0";
const DOWNLOAD: &str = "https://github.com/eribertocz/accipiter/releases/download/v0.9.0/";
const ASSETS: &str = "https://objects.githubusercontent.com/assets/";

/// An invented GitHub serving every file of the fixture through a redirect, but `withheld`.
fn github_of(files: &ReleaseFiles, withheld: &[String]) -> InventedGithub {
    github_at(RELEASE, DOWNLOAD, files, withheld)
}

/// An invented GitHub serving the listing at `release` and the files under `download`.
fn github_at(release: &str, download: &str, files: &ReleaseFiles, withheld: &[String]) -> InventedGithub {
    let mut github = InventedGithub::default();
    let names: Vec<&str> = files
        .names()
        .into_iter()
        .filter(|name| !withheld.iter().any(|w| w == name))
        .collect();
    let assets: Vec<serde_json::Value> = names.iter().map(|name| serde_json::json!({ "name": name })).collect();
    let listing = serde_json::to_vec(&serde_json::json!({ "assets": assets })).expect("a listing");
    github.answers.insert(release.to_owned(), (200, None, listing));
    for name in names {
        let content = files.get(name).expect("a file").to_vec();
        let redirect = format!("{ASSETS}{name}");
        github
            .answers
            .insert(format!("{download}{name}"), (302, Some(redirect.clone()), Vec::new()));
        github.answers.insert(redirect, (200, None, content));
    }
    github
}

fn fixture() -> ReleaseFiles {
    Release::service()
        .with_image(Platform::LinuxX64)
        .with_elf_programs()
        .signed_by(Signer::new(
            "https://github.com/eribertocz/accipiter",
            ".github/workflows/release.yml",
            1_472_577_652,
            63_833_131,
        ))
        .build()
        .expect("a fixture release")
}

fn scratch(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("a directory");
    path
}

/// A path in the scratch directory where nothing exists yet.
fn absent(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn release_command() -> Command {
    Command {
        source: Source::Release(
            Deliverer::Module(Module::Accipiter),
            Version::parse("0.9.0").expect("a version"),
        ),
        report: None,
    }
}

/// The report of a command with a transport that is counted each time it is made.
fn report_with(command: &Command, transport: Option<&InventedGithub>, made: &Cell<u32>, downloads: &Path) -> Report {
    let make = || -> Option<Box<dyn Transport>> {
        made.set(made.get() + 1);
        let github = transport?;
        Some(Box::new(Shared(github.answers.clone())))
    };
    let downloads = downloads.to_path_buf();
    let directory = move |_: Deliverer, _: &Version| downloads.clone();
    let context = Context {
        verifier: &Accepting,
        trust: Path::new("trust"),
        transport: &make,
        downloads: &directory,
    };
    report_of(command, &context)
}

/// A transport made from a copy of the answers of an invented GitHub.
struct Shared(BTreeMap<String, (u16, Option<String>, Vec<u8>)>);

impl Transport for Shared {
    fn get(&self, url: &str, body: &mut dyn Write) -> Result<Answer, TransportError> {
        let github = InventedGithub {
            answers: self.0.clone(),
            asked: RefCell::default(),
        };
        github.get(url, body)
    }
}

fn codes(report: &Report) -> Vec<(Code, String, String)> {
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

#[test]
fn dlv_14_13_the_two_forms_of_the_command_and_invalid_arguments() {
    let arguments = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let directory = parse(arguments("check releases --report out.json")).expect("a command");
    assert_eq!(directory.source, Source::Directory(PathBuf::from("releases")));
    assert_eq!(directory.report, Some(PathBuf::from("out.json")));
    let release = parse(arguments("check --release ceyx 0.2.0")).expect("a command");
    assert_eq!(
        release.source,
        Source::Release(
            Deliverer::Module(Module::Ceyx),
            Version::parse("0.2.0").expect("a version")
        )
    );
    for invalid in [
        "verify releases",
        "check",
        "check --release ceyx",
        "check --release unknown 0.2.0",
        "check --release ceyx v0.2.0",
        "check one two",
        "check releases --report",
        "check releases --verbose",
    ] {
        assert_eq!(parse(arguments(invalid)), Err(InvalidArguments), "{invalid}");
    }
}

#[test]
fn eng_1_14_case_6_check_directory_opens_no_connection() {
    let files = fixture();
    let directory = scratch("local");
    files.write_to(&directory).expect("the files are written");
    let command = Command {
        source: Source::Directory(directory.clone()),
        report: None,
    };
    let made = Cell::new(0);
    let github = github_of(&files, &[]);
    let with_network = report_with(&command, Some(&github), &made, &scratch("unused-1"));
    let without_network = report_with(&command, None, &made, &scratch("unused-2"));
    assert_eq!(made.get(), 0, "no transport is made for a directory");
    assert_eq!(with_network.to_json(), without_network.to_json());
}

#[test]
fn dlv_14_7_case_6b_release_when_the_download_fails() {
    let made = Cell::new(0);
    let report = report_with(&release_command(), None, &made, &absent("failed"));
    assert_eq!(made.get(), 1);
    assert_eq!(
        codes(&report),
        [(
            Code::CheckIncomplete,
            "DLV-14.7".to_owned(),
            "accipiter-0.9.0-release.json".to_owned()
        )]
    );
    let empty = InventedGithub::default();
    let unlisted = report_with(&release_command(), Some(&empty), &made, &absent("unlisted"));
    assert_eq!(codes(&unlisted), codes(&report));
}

#[test]
fn dlv_14_16_case_4l_the_release_of_ornis_is_listed_from_the_repository_ornis() {
    let arguments = ["check", "--release", "ornis", "0.1.0"].map(str::to_owned);
    let command = parse(arguments).expect("a command for the release of ornis");
    let version = Version::parse("0.1.0").expect("a version");
    assert_eq!(command.source, Source::Release(Deliverer::Ornis, version.clone()));
    let files = Release::ornis()
        .with_elf_programs()
        .signed_by(Signer::new(
            "https://github.com/eribertocz/ornis",
            ".github/workflows/release.yml",
            1_472_578_545,
            63_833_131,
        ))
        .build()
        .expect("a fixture release of ornis");
    let github = github_at(
        "https://api.github.com/repos/eribertocz/ornis/releases/tags/v0.1.0",
        "https://github.com/eribertocz/ornis/releases/download/v0.1.0/",
        &files,
        &[],
    );
    let made = Cell::new(0);
    let report = report_with(&command, Some(&github), &made, &absent("ornis-release"));
    assert_eq!(codes(&report), []);
    assert_eq!(report.module(), Some(Deliverer::Ornis));
    assert_eq!(report.version(), Some(&version));
    let elsewhere = github_of(&files, &[]);
    let unlisted = report_with(&command, Some(&elsewhere), &made, &absent("ornis-elsewhere"));
    assert_eq!(codes(&unlisted)[0].0, Code::CheckIncomplete);
}

#[test]
fn dlv_14_2_case_7_release_with_a_file_missing_on_the_server() {
    let files = fixture();
    let bill = files.bill_name(Platform::MacosX64);
    let github = github_of(&files, std::slice::from_ref(&bill));
    let made = Cell::new(0);
    let downloads = absent("downloads");
    let report = report_with(&release_command(), Some(&github), &made, &downloads);
    assert!(codes(&report).contains(&(Code::FileMissing, "DLV-5.4".to_owned(), bill)));
    assert!(!downloads.exists(), "the downloaded files are removed");
}

#[test]
fn dlv_14_7_release_with_a_listed_file_that_cannot_be_downloaded() {
    let files = fixture();
    let archive = files.archive_name(Platform::MacosArm64);
    let mut github = github_of(&files, &[]);
    github.answers.remove(&format!("{ASSETS}{archive}"));
    let made = Cell::new(0);
    let report = report_with(&release_command(), Some(&github), &made, &absent("broken"));
    assert!(codes(&report).contains(&(Code::CheckIncomplete, "DLV-14.7".to_owned(), archive)));
}

#[test]
fn eng_1_14_a_redirect_to_another_host_is_not_followed() {
    let files = fixture();
    let archive = files.archive_name(Platform::MacosArm64);
    let mut github = github_of(&files, &[]);
    let elsewhere = format!("https://downloads.example.com/{archive}");
    github
        .answers
        .insert(format!("{DOWNLOAD}{archive}"), (302, Some(elsewhere), Vec::new()));
    let made = Cell::new(0);
    let report = report_with(&release_command(), Some(&github), &made, &absent("elsewhere"));
    assert!(codes(&report).contains(&(Code::CheckIncomplete, "DLV-14.7".to_owned(), archive)));
}

#[test]
fn eng_1_14_only_the_hosts_of_cfg_3_are_allowed() {
    for allowed in [
        RELEASE,
        "https://github.com/eribertocz/ceyx/releases/download/v0.2.0/ceyx-0.2.0-release.json",
        "https://objects.githubusercontent.com/x",
        "https://release-assets.githubusercontent.com/x?y=1",
    ] {
        assert!(is_allowed(allowed), "{allowed}");
    }
    for refused in [
        "http://github.com/eribertocz/ceyx",
        "https://example.com/",
        "https://github.com.example.com/",
        "https://user@github.com/",
        "https://github.com:8443/",
        "https://raw.githubusercontent.com/x",
    ] {
        assert!(!is_allowed(refused), "{refused}");
    }
    assert_eq!(path_segment("a b/c.json"), "a%20b%2Fc.json");
}

#[test]
fn dlv_14_5_one_line_per_group_and_the_report_file() {
    let files = fixture();
    let directory = scratch("lines");
    files.write_to(&directory).expect("the files are written");
    let report = scratch("lines-report").join("report.json");
    let command = Command {
        source: Source::Directory(directory),
        report: Some(report.clone()),
    };
    let never = || -> Option<Box<dyn Transport>> { None };
    let downloads = |_: Deliverer, _: &Version| PathBuf::new();
    let context = Context {
        verifier: &Accepting,
        trust: Path::new("trust"),
        transport: &never,
        downloads: &downloads,
    };
    let mut output = Vec::new();
    let code = run(&command, &context, &mut output);
    assert_eq!(code, 0);
    assert_eq!(output, b"ok DLV-2\nok DLV-3\nok DLV-4\nok DLV-5\nok DLV-14\n");
    let written = std::fs::read_to_string(&report).expect("the report is written");
    assert!(written.contains("\"findings\": []"));
}

#[test]
fn tec_5_4_a_program_built_without_the_sha256_verifies_nothing() {
    assert_eq!(expected_sha256(None), None);
    let digest = "ab".repeat(32);
    assert_eq!(expected_sha256(Some(&digest)), Sha256::from_hex(&digest));
    assert_eq!(expected_sha256(Some(&digest.to_uppercase())), None);
    assert_eq!(expected_sha256(Some("ab")), None);
    let request = Request::new("a.sigstore.json", "trust", "a");
    let policy = SignerPolicy::new(
        "https://github.com/eribertocz/ceyx",
        ".github/workflows/release.yml",
        "0.2.0",
        1,
        2,
    );
    assert_eq!(Unavailable.verify(&request, &policy), Verdict::Incomplete);
    let (verifier, trust) = located(Path::new("bin"), None);
    assert_eq!(verifier.verify(&request, &policy), Verdict::Incomplete);
    assert_eq!(trust, Path::new("bin").join("trust"));
}

#[test]
fn dlv_14_15_the_user_agent_and_the_directory_of_a_download() {
    assert_eq!(AGENT, concat!("ornis-delivery/", env!("CARGO_PKG_VERSION")));
    let version = Version::parse("0.2.0").expect("a version");
    let directory = download_directory(Deliverer::Module(Module::Ceyx), &version);
    assert!(directory.starts_with(std::env::temp_dir()));
    let name = directory.file_name().and_then(|name| name.to_str()).expect("a name");
    assert_eq!(name, format!("ornis-delivery-ceyx-0.2.0-{}", std::process::id()));
}

#[test]
fn dlv_14_15_the_downloaded_files_are_removed_when_the_check_ends() {
    let files = fixture();
    let github = github_of(&files, &[]);
    let made = Cell::new(0);
    let downloads = absent("removed");
    let report = report_with(&release_command(), Some(&github), &made, &downloads);
    assert_eq!(codes(&report), []);
    assert!(!downloads.exists());
}

#[test]
fn dlv_14_13_a_directory_that_cannot_be_listed() {
    let command = Command {
        source: Source::Directory(scratch("absent").join("absent")),
        report: None,
    };
    let made = Cell::new(0);
    let report = report_with(&command, None, &made, &scratch("unused-3"));
    assert_eq!(
        codes(&report),
        [(
            Code::CheckIncomplete,
            "DLV-14.7".to_owned(),
            "<module>-<version>-release.json".to_owned()
        )]
    );
}

#[test]
fn dlv_14_15_a_download_directory_that_already_exists_is_not_used() {
    let files = fixture();
    let github = github_of(&files, &[]);
    let made = Cell::new(0);
    let downloads = scratch("taken");
    std::fs::write(downloads.join("planted"), b"invented").expect("a file");
    let report = report_with(&release_command(), Some(&github), &made, &downloads);
    assert_eq!(
        codes(&report),
        [(
            Code::CheckIncomplete,
            "DLV-14.7".to_owned(),
            "accipiter-0.9.0-release.json".to_owned()
        )]
    );
    assert!(
        downloads.join("planted").exists(),
        "a directory of another is left as it was"
    );
}

/// A transport that notes the mode of the download directory while the release downloads.
#[cfg(unix)]
struct Noting {
    answers: Shared,
    directory: PathBuf,
    modes: std::sync::Arc<std::sync::Mutex<Vec<u32>>>,
}

#[cfg(unix)]
impl Transport for Noting {
    fn get(&self, url: &str, body: &mut dyn Write) -> Result<Answer, TransportError> {
        use std::os::unix::fs::PermissionsExt;
        if let (Ok(metadata), Ok(mut modes)) = (std::fs::metadata(&self.directory), self.modes.lock()) {
            modes.push(metadata.permissions().mode() & 0o777);
        }
        self.answers.get(url, body)
    }
}

#[cfg(unix)]
#[test]
fn dlv_14_15_the_download_directory_is_only_for_its_user() {
    let github = github_of(&fixture(), &[]);
    let downloads = absent("own");
    let modes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let make = || -> Option<Box<dyn Transport>> {
        Some(Box::new(Noting {
            answers: Shared(github.answers.clone()),
            directory: downloads.clone(),
            modes: modes.clone(),
        }))
    };
    let directory = |_: Deliverer, _: &Version| downloads.clone();
    let context = Context {
        verifier: &Accepting,
        trust: Path::new("trust"),
        transport: &make,
        downloads: &directory,
    };
    assert_eq!(codes(&report_of(&release_command(), &context)), []);
    let modes = modes.lock().expect("the modes").clone();
    assert!(!modes.is_empty());
    assert!(modes.iter().all(|mode| *mode == 0o700), "{modes:?}");
}

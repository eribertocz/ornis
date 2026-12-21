//! The candidates, their pinned files and their settings (PRT-3.1, PRT-3.2, PRT-2.4).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_practical_test::candidate::CandidateName;
use ornis_practical_test::candidate_file::{get_candidate, sha256_hexadecimal};
use ornis_practical_test::catalog::{Key, Message};
use ornis_practical_test::download::{Fetch, allowed_target};
use ornis_practical_test::layout::{Layout, System, data_folder};
use ornis_practical_test::pins::{Pins, settings};
use ornis_practical_test::steps::StepFailed;
use std::cell::RefCell;
use std::path::PathBuf;
use support::{Recorder, TemporaryFolder};

/// A server of invented files, by address, that counts its requests.
struct Served {
    files: Vec<(String, Vec<u8>)>,
    requests: RefCell<Vec<String>>,
}

impl Fetch for Served {
    fn fetch(&self, url: &str) -> std::io::Result<Vec<u8>> {
        self.requests.borrow_mut().push(url.to_owned());
        self.files
            .iter()
            .find(|(address, _)| address == url)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
    }
}

const PROGRAM: &[u8] = b"an invented program";
const URL: &str = "https://github.com/example/candidate/releases/download/v1.0.0/candidate_linux_amd64";

fn pins(sha256: &str) -> Pins {
    Pins::parse(&format!(
        r#"{{"candidates": [
            {{"candidate": "pocket-id", "version": "1.0.0", "files": [
                {{"platform": "linux-x86-64", "url": "{URL}", "sha256": "{sha256}"}}
            ], "environment": {{"APP_URL": "https://{{installation}}-id.local:8443", "DB": "{{state}}/data", "KEY_FILE": "{{credentials}}/encryption-key"}}}},
            {{"candidate": "rauthy", "version": "0.38.4", "files": [], "environment": {{}}}}
        ]}}"#
    ))
    .expect("invented pins")
}

fn served() -> Served {
    Served {
        files: vec![(URL.to_owned(), PROGRAM.to_vec())],
        requests: RefCell::new(Vec::new()),
    }
}

fn layout(folder: &TemporaryFolder) -> Layout {
    Layout::new(System::Linux, folder.path().join("data"), CandidateName::PocketId)
}

#[test]
fn prt_3_1_the_file_of_the_platform_is_kept_in_files_when_its_sha256_is_the_pinned_one() {
    let folder = TemporaryFolder::new("prt-3-1-match");
    let pins = pins(&sha256_hexadecimal(PROGRAM));
    let pin = pins.of(CandidateName::PocketId).expect("a pin");
    let mut output = Recorder::default();
    let path = get_candidate(pin, "linux-x86-64", &layout(&folder), &served(), &mut output).expect("the candidate");
    assert_eq!(path, folder.path().join("data/pocket-id/files/candidate_linux_amd64"));
    assert_eq!(std::fs::read(&path).expect("the program"), PROGRAM);
    assert!(output.messages.is_empty());
}

#[test]
fn prt_3_1_a_file_whose_sha256_differs_is_never_kept_and_prints_mismatch() {
    let folder = TemporaryFolder::new("prt-3-1-mismatch");
    let pins = pins(&sha256_hexadecimal(b"another program"));
    let pin = pins.of(CandidateName::PocketId).expect("a pin");
    let mut output = Recorder::default();
    let result = get_candidate(pin, "linux-x86-64", &layout(&folder), &served(), &mut output);
    assert_eq!(result, Err(StepFailed));
    assert_eq!(
        output.messages,
        vec![Message::new(Key::Mismatch).with("candidate", "pocket-id")]
    );
    assert!(
        !folder
            .path()
            .join("data/pocket-id/files/candidate_linux_amd64")
            .exists()
    );
}

#[test]
fn prt_3_1_a_platform_with_no_file_prints_no_file_and_fails_the_step() {
    let folder = TemporaryFolder::new("prt-3-1-no-file");
    let pins = pins(&sha256_hexadecimal(PROGRAM));
    for (candidate, platform) in [
        (CandidateName::PocketId, "windows-x86-64"),
        (CandidateName::Rauthy, "linux-x86-64"),
    ] {
        let pin = pins.of(candidate).expect("a pin");
        let mut output = Recorder::default();
        let served = served();
        let result = get_candidate(pin, platform, &layout(&folder), &served, &mut output);
        assert_eq!(result, Err(StepFailed));
        assert_eq!(
            output.messages,
            vec![Message::new(Key::NoFile).with("candidate", candidate.as_str())]
        );
        assert!(served.requests.borrow().is_empty());
    }
}

#[test]
fn prt_3_1_a_kept_file_with_the_pinned_sha256_is_not_downloaded_again() {
    let folder = TemporaryFolder::new("prt-3-1-kept");
    let pins = pins(&sha256_hexadecimal(PROGRAM));
    let pin = pins.of(CandidateName::PocketId).expect("a pin");
    let served = served();
    let mut output = Recorder::default();
    get_candidate(pin, "linux-x86-64", &layout(&folder), &served, &mut output).expect("the first run");
    get_candidate(pin, "linux-x86-64", &layout(&folder), &served, &mut output).expect("the second run");
    assert_eq!(served.requests.borrow().len(), 1);
}

#[test]
fn prt_3_1_the_pinned_file_lists_both_candidates_and_rauthy_has_no_program() {
    let pins = Pins::pinned().expect("the pinned file of the specification");
    let pocket_id = pins.of(CandidateName::PocketId).expect("Pocket ID");
    assert_eq!(pocket_id.version, "3.3.0");
    assert_eq!(pocket_id.files.len(), 5);
    assert!(
        pocket_id
            .files
            .iter()
            .all(|file| allowed_target(&file.url).is_some() && file.sha256.len() == 64)
    );
    let rauthy = pins.of(CandidateName::Rauthy).expect("Rauthy");
    assert!(rauthy.files.is_empty());
}

#[test]
fn prt_2_5_the_download_reaches_only_the_release_hosts_over_https() {
    assert_eq!(
        allowed_target(URL),
        Some((
            "github.com",
            "/example/candidate/releases/download/v1.0.0/candidate_linux_amd64"
        ))
    );
    assert!(allowed_target("https://objects.githubusercontent.com/x").is_some());
    assert!(allowed_target("http://github.com/x").is_none());
    assert!(allowed_target("https://github.com:444/x").is_none());
    assert!(allowed_target("https://example.com/x").is_none());
    assert!(allowed_target("https://user@github.com/x").is_none());
}

#[test]
fn prt_3_2_the_settings_are_the_pinned_ones_with_the_placeholders_replaced() {
    let pins = pins("0");
    let pin = pins.of(CandidateName::PocketId).expect("a pin");
    let filled = settings(
        pin,
        "office",
        "/var/lib/ornis-practical-test-pocket-id",
        "/run/credentials/unit",
    );
    let expected: Vec<(&str, &str)> = vec![
        ("APP_URL", "https://office-id.local:8443"),
        ("DB", "/var/lib/ornis-practical-test-pocket-id/data"),
        ("KEY_FILE", "/run/credentials/unit/encryption-key"),
    ];
    assert_eq!(
        filled
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn prt_3_2_the_pinned_settings_of_pocket_id_serve_tls_on_8443_and_turn_off_outbound_connections() {
    let pins = Pins::pinned().expect("the pinned file");
    let pin = pins.of(CandidateName::PocketId).expect("Pocket ID");
    let filled = settings(pin, "office", "/state", "/credentials");
    for (name, value) in [
        ("PORT", "8443"),
        ("APP_URL", "https://office-id.local:8443"),
        ("TLS_CERT_FILE", "/credentials/leaf.pem"),
        ("TLS_KEY_FILE", "/credentials/leaf-key.pem"),
        ("ENCRYPTION_KEY_FILE", "/credentials/encryption-key"),
        ("STATIC_API_KEY_FILE", "/credentials/static-api-key"),
        ("ANALYTICS_DISABLED", "true"),
        ("VERSION_CHECK_DISABLED", "true"),
        ("ALLOW_USER_SIGNUPS", "disabled"),
        ("SMTP_ENABLED", "false"),
    ] {
        assert_eq!(filled.get(name).map(String::as_str), Some(value), "{name}");
    }
    assert!(filled.values().all(|value| !value.contains('{')));
}

#[test]
fn prt_2_4_the_data_and_the_files_of_the_candidate_are_where_the_rule_puts_them() {
    assert_eq!(
        data_folder(System::Linux, None),
        PathBuf::from("/var/lib/ornis-practical-test")
    );
    let windows = data_folder(System::Windows, Some(PathBuf::from("D:\\ProgramData")));
    assert_eq!(windows, PathBuf::from("D:\\ProgramData").join("ornis-practical-test"));
    let linux = Layout::new(System::Linux, PathBuf::from("/data"), CandidateName::PocketId);
    assert_eq!(linux.files(), PathBuf::from("/data/pocket-id/files"));
    assert_eq!(linux.credentials(), PathBuf::from("/data/pocket-id/files"));
    assert_eq!(linux.authority(), PathBuf::from("/data/authority"));
    let windows = Layout::new(System::Windows, PathBuf::from("/data"), CandidateName::PocketId);
    assert_eq!(windows.files(), PathBuf::from("/data/pocket-id"));
    assert_eq!(windows.credentials(), PathBuf::from("/data/pocket-id/credentials"));
    assert_eq!(windows.windows_state(), PathBuf::from("/data/pocket-id/state"));
    assert_eq!(
        windows.host_copy(),
        PathBuf::from("/data/pocket-id/ornis-practical-test.exe")
    );
}

//! The program is checked before every run (TEC-5.4): another program never runs.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_sigstore::{Program, Request, Sha256, SignerPolicy, Verdict, Verifier};
use std::path::{Path, PathBuf};

fn policy() -> SignerPolicy {
    SignerPolicy::new(
        "https://github.com/invented-owner/invented-module",
        ".github/workflows/release.yml",
        "1.2.3",
        1_000_001,
        2_000_002,
    )
}

/// A directory of its own for one test, under the target directory.
fn directory(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("the test directory is created");
    path
}

/// A request for invented files of the directory.
fn request(directory: &Path) -> Request {
    Request::new(
        directory.join("file.sigstore.json"),
        directory.join("trust"),
        directory.join("file"),
    )
}

#[test]
fn tec_5_4_case_14c_a_program_with_another_sha256_is_incomplete() {
    let directory = directory("another-sha256");
    let path = directory.join("ornis-sigstore");
    std::fs::write(&path, b"an invented program").expect("the program is written");
    let program = Program::new(&path, Sha256::of(b"the program built with ornis-delivery"));
    assert_eq!(program.verify(&request(&directory), &policy()), Verdict::Incomplete);
}

#[test]
fn tec_5_4_a_missing_program_is_incomplete() {
    let directory = directory("missing-program");
    let program = Program::new(directory.join("ornis-sigstore"), Sha256::of(b""));
    assert_eq!(program.verify(&request(&directory), &policy()), Verdict::Incomplete);
}

#[test]
fn tec_5_4_the_program_is_the_verifier_the_check_is_given() {
    let directory = directory("verifier");
    let program = Program::new(directory.join("ornis-sigstore"), Sha256::of(b""));
    let verifier: &dyn Verifier = &program;
    let request = request(&directory);
    assert_eq!(verifier.verify(&request, &policy()), Verdict::Incomplete);
    assert_eq!(request.bundle(), directory.join("file.sigstore.json"));
    assert_eq!(request.trust(), directory.join("trust"));
    assert_eq!(request.file(), directory.join("file"));
}

#[test]
fn tec_5_4_a_sha256_is_read_from_its_64_hexadecimal_digits() {
    let digest = Sha256::of(b"abc");
    let text = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(Sha256::from_hex(text), Some(digest));
    assert_eq!(Sha256::from_hex(&text[1..]), None);
    assert_eq!(Sha256::from_hex(&text.replace('b', "g")), None);
}

#[cfg(unix)]
mod unix {
    //! The program runs only after its hash is checked: a script stands for the verifier.
    #![allow(clippy::expect_used, reason = "a test module: a failed expectation is a failed test")]

    use super::{directory, policy, request};
    use ornis_sigstore::{Program, Sha256, Verdict};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// Writes an executable script that records its run and prints a verified object.
    fn script(path: &Path, marker: &Path) -> Vec<u8> {
        let text = format!(
            "#!/bin/sh\ntouch '{}'\nprintf '%s\\n' '{{\"result\":\"verified\",\"extensions\":{{\
             \"build_trigger\":\"push\",\"runner_environment\":\"github-hosted\",\
             \"source_repository_identifier\":\"1000001\",\"source_repository_owner_identifier\":\"2000002\",\
             \"source_repository_ref\":\"refs/tags/v1.2.3\"}}}}'\n",
            marker.display()
        );
        std::fs::write(path, &text).expect("the script is written");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).expect("the script is executable");
        text.into_bytes()
    }

    #[test]
    fn tec_5_4_case_14c_another_program_is_never_run() {
        let directory = directory("never-run");
        let (path, marker) = (directory.join("ornis-sigstore"), directory.join("ran"));
        script(&path, &marker);
        let program = Program::new(&path, Sha256::of(b"the program built with ornis-delivery"));
        assert_eq!(program.verify(&request(&directory), &policy()), Verdict::Incomplete);
        assert!(!marker.exists(), "a program with another SHA-256 ran");
    }

    #[test]
    fn tec_5_4_the_program_built_with_it_runs_and_its_result_is_read() {
        let directory = directory("runs");
        let (path, marker) = (directory.join("ornis-sigstore"), directory.join("ran"));
        let bytes = script(&path, &marker);
        let program = Program::new(&path, Sha256::of(&bytes));
        assert_eq!(program.verify(&request(&directory), &policy()), Verdict::Verified);
        assert!(marker.exists(), "the program did not run");
    }
}

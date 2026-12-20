//! What the tests of the check share: fixture releases written into a directory of their own,
//! and the test verifier that reads the invented bundles of the fixtures.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use ornis_release_files::{Classified, NamedFile, Sha256, classify};
use ornis_sigstore::{Request, SignerPolicy, Verdict, Verifier};
use ornis_test_fixtures::{Release, ReleaseFiles, Signer};
use serde_json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// The identity CMP-6 records for Accipiter, as the fixtures sign with it.
pub fn accipiter_signer() -> Signer {
    Signer::new(
        "https://github.com/eribertocz/accipiter",
        ".github/workflows/release.yml",
        1_472_577_652,
        63_833_131,
    )
}

/// A directory of its own for one test, under the target directory.
pub fn directory(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("the test directory is created");
    path
}

/// The files of a fixture release, written into a directory of their own.
pub fn written(name: &str, release: Release) -> (PathBuf, ReleaseFiles) {
    let files = release.build().expect("a fixture release");
    let path = directory(name);
    files.write_to(&path).expect("the files are written");
    (path, files)
}

/// The release files and the signatures among the names, each by the file it is or signs.
pub fn classified(files: &ReleaseFiles) -> (Vec<NamedFile>, Vec<NamedFile>) {
    let (mut release, mut signatures) = (Vec::new(), Vec::new());
    for name in files.names() {
        match classify(name) {
            Ok(Classified::Release(file)) => release.push(file),
            Ok(Classified::Signature(file)) => signatures.push(file),
            _ => {}
        }
    }
    (release, signatures)
}

/// A verifier that reads the invented test bundles of the fixtures: the bundle is invalid when
/// it is not one, or when its subject is not the file by name and SHA-256; its signer is
/// unexpected when its subject or identifiers are not those of the policy. Every request is
/// kept, and a verifier may be told to be unable to run.
#[derive(Default)]
pub struct TestVerifier {
    pub requests: RefCell<Vec<(Request, String)>>,
    pub unable: bool,
}

impl TestVerifier {
    /// A verifier that cannot run, as a program with another SHA-256 (TEC-5.4).
    pub fn unable() -> Self {
        Self {
            requests: RefCell::default(),
            unable: true,
        }
    }

    fn verdict(request: &Request, policy: &SignerPolicy) -> Option<Verdict> {
        let bundle: Value = serde_json::from_slice(&std::fs::read(request.bundle()).ok()?).ok()?;
        let bundle = bundle.get("invented_test_bundle")?;
        let file = std::fs::read(request.file()).ok()?;
        let name = request.file().file_name()?.to_str()?;
        let subject = &bundle["subject"];
        if subject["name"] != name || subject["sha256"] != Sha256::of(&file).to_hex() {
            return Some(Verdict::SignatureInvalid);
        }
        let signer = &bundle["signer"];
        let expected = signer["subject"] == policy.subject()
            && signer["repository_identifier"].as_str() == Some(policy.repository_identifier().to_string().as_str())
            && signer["owner_identifier"].as_str() == Some(policy.owner_identifier().to_string().as_str());
        Some(if expected {
            Verdict::Verified
        } else {
            Verdict::SignerUnexpected
        })
    }
}

impl Verifier for TestVerifier {
    fn verify(&self, request: &Request, policy: &SignerPolicy) -> Verdict {
        self.requests.borrow_mut().push((request.clone(), policy.subject()));
        if self.unable {
            return Verdict::Incomplete;
        }
        Self::verdict(request, policy).unwrap_or(Verdict::SignatureInvalid)
    }
}

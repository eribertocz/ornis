//! Where `ornis-delivery` finds `ornis-sigstore` and the trust material (TEC-5.4, DLV-14.10): in
//! the directory of the program that runs it. The SHA-256 of the `ornis-sigstore` built with it
//! is given at build time in the build variable `ORNIS_SIGSTORE_SHA256`; a program built without
//! it verifies nothing, and every signature is `ORN_DLV_CHECK_INCOMPLETE`.

use ornis_sigstore::{Program, Request, Sha256, SignerPolicy, Verdict, Verifier};
use std::path::{Path, PathBuf};

/// The SHA-256 of the `ornis-sigstore` built with this program, as the build variable gives it.
const BUILT_SIGSTORE_SHA256: Option<&str> = option_env!("ORNIS_SIGSTORE_SHA256");

/// The file name of the verifier on this platform.
const SIGSTORE_FILE: &str = if cfg!(windows) {
    "ornis-sigstore.exe"
} else {
    "ornis-sigstore"
};

/// The directory of the trust material of DLV-14.10, next to the program.
const TRUST_DIRECTORY: &str = "trust";

/// A verifier that verifies nothing: the program was built without the SHA-256 of its
/// `ornis-sigstore`, or its own directory is unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unavailable;

impl Verifier for Unavailable {
    fn verify(&self, _: &Request, _: &SignerPolicy) -> Verdict {
        Verdict::Incomplete
    }
}

/// The SHA-256 of a build variable: 64 lower-case hexadecimal digits, nothing else.
pub fn expected_sha256(text: Option<&str>) -> Option<Sha256> {
    let text = text?;
    let lower = text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if lower { Sha256::from_hex(text) } else { None }
}

/// The verifier and the trust directory next to a program in `directory`.
pub fn located(directory: &Path, expected: Option<Sha256>) -> (Box<dyn Verifier>, PathBuf) {
    let trust = directory.join(TRUST_DIRECTORY);
    match expected {
        Some(expected) => (Box::new(Program::new(directory.join(SIGSTORE_FILE), expected)), trust),
        None => (Box::new(Unavailable), trust),
    }
}

/// The verifier and the trust directory of this program, as it was built.
pub fn verifier_of_this_program() -> (Box<dyn Verifier>, PathBuf) {
    let directory = std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(Path::to_path_buf));
    match directory {
        Some(directory) => located(&directory, expected_sha256(BUILT_SIGSTORE_SHA256)),
        None => (Box::new(Unavailable), PathBuf::from(TRUST_DIRECTORY)),
    }
}

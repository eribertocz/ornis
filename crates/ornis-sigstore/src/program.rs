//! The verifier program, checked before every run (TEC-5.4).

use crate::{Sha256, SignerPolicy, Verdict, Verifier, interpret};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The program `ornis-sigstore` and the SHA-256 of the one built with this program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    path: PathBuf,
    expected: Sha256,
}

/// The files of one verification: the bundle, the trust directory of DLV-14.10 and the
/// release file the bundle signs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    bundle: PathBuf,
    trust: PathBuf,
    file: PathBuf,
}

impl Request {
    /// A verification of the bundle of a release file with the trust directory.
    pub fn new(bundle: impl Into<PathBuf>, trust: impl Into<PathBuf>, file: impl Into<PathBuf>) -> Self {
        Self {
            bundle: bundle.into(),
            trust: trust.into(),
            file: file.into(),
        }
    }

    /// The bundle to verify.
    pub fn bundle(&self) -> &Path {
        &self.bundle
    }

    /// The trust directory of DLV-14.10.
    pub fn trust(&self) -> &Path {
        &self.trust
    }

    /// The release file the bundle signs.
    pub fn file(&self) -> &Path {
        &self.file
    }
}

impl Program {
    /// The program at this path, expected to have this SHA-256.
    pub fn new(path: impl Into<PathBuf>, expected: Sha256) -> Self {
        Self {
            path: path.into(),
            expected,
        }
    }

    /// Verifies one bundle: the program runs only when its SHA-256 is the expected one; any
    /// other program, or a run that fails, is incomplete (TEC-5.4, DLV-14.7).
    pub fn verify(&self, request: &Request, policy: &SignerPolicy) -> Verdict {
        if !self.is_expected() {
            return Verdict::Incomplete;
        }
        let output = Command::new(&self.path)
            .arg("verify")
            .args(["--bundle".as_ref(), request.bundle.as_os_str()])
            .args(["--trust".as_ref(), request.trust.as_os_str()])
            .args(["--issuer", policy.issuer()])
            .args(["--subject".to_owned(), policy.subject()])
            .args(["--file".as_ref(), request.file.as_os_str()])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        match output {
            Ok(output) => interpret(output.status.code(), &output.stdout, policy),
            Err(_) => Verdict::Incomplete,
        }
    }

    /// Whether the file of the program has the expected SHA-256.
    fn is_expected(&self) -> bool {
        program_digest(&self.path).is_some_and(|digest| digest == self.expected)
    }
}

/// The SHA-256 of the program file, `None` when it cannot be read.
fn program_digest(path: &Path) -> Option<Sha256> {
    std::fs::read(path).ok().map(|bytes| Sha256::of(&bytes))
}

impl Verifier for Program {
    fn verify(&self, request: &Request, policy: &SignerPolicy) -> Verdict {
        Program::verify(self, request, policy)
    }
}

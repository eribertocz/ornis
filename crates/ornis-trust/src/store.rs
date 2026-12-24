//! The interface of the trust in a root.

use aws_lc_rs::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::ErrorKind;

/// The SHA-256 of a certificate, as 64 lower-case hexadecimal digits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Fingerprint(String);

impl Fingerprint {
    /// That of the certificate `der`.
    pub fn of(der: &[u8]) -> Self {
        let bytes = digest(&SHA256, der);
        Self(bytes.as_ref().iter().map(|byte| format!("{byte:02x}")).collect())
    }

    /// The digits.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Fingerprint {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let is_one = text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        is_one.then_some(Self(text)).ok_or("not a fingerprint")
    }
}

impl From<Fingerprint> for String {
    fn from(fingerprint: Fingerprint) -> Self {
        fingerprint.0
    }
}

/// A root that was checked, in both of its forms.
#[derive(Clone, Copy, Debug)]
pub struct Root<'root> {
    /// The certificate in DER.
    pub der: &'root [u8],
    /// The same certificate in PEM.
    pub pem: &'root str,
}

impl Root<'_> {
    /// Its fingerprint.
    pub fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of(self.der)
    }
}

/// Something that `ornis` changed so that a root is trusted, by which it is put back: only what is recorded
/// as one is ever changed again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "in", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Kept {
    /// A certificate in the store of the system.
    Store {
        /// Its fingerprint.
        fingerprint: Fingerprint,
    },
    /// A file.
    File {
        /// Its path.
        path: String,
        /// What it held before, or `null` when it did not exist.
        before: Option<String>,
        /// What it holds now.
        after: String,
        /// The folders above it that did not exist, the first made first.
        folders: Vec<String>,
    },
}

/// Why the trust was not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustError {
    /// This system has no store that is known here.
    NoStore,
    /// A policy file of a browser is not one that can be added to: a person has to look at it.
    Policy,
    /// A tool of the system ended with a failure: the tool.
    Tool(&'static str),
    /// Any other failure of the system.
    Failed(ErrorKind),
}

impl From<std::io::Error> for TrustError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.kind())
    }
}

impl fmt::Display for TrustError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoStore => formatter.write_str("the store of certificates of this system is not known"),
            Self::Policy => formatter.write_str("a policy file of a browser cannot be read"),
            Self::Tool(tool) => write!(formatter, "{tool} failed"),
            Self::Failed(kind) => write!(formatter, "the store of certificates failed: {kind}"),
        }
    }
}

impl std::error::Error for TrustError {}

/// The trust of a computer in one root.
///
/// The caller keeps the record: it asks for a plan, writes it on the disk, and only then lets the root be
/// trusted, so that after a power cut everything is put back as it was.
pub trait TrustStore: Send + Sync {
    /// What trusting `root` will change. It changes nothing.
    fn plan(&self, root: Root<'_>) -> Result<Vec<Kept>, TrustError>;

    /// Trust `root`, whose plan is `plan`.
    fn trust(&self, root: Root<'_>, plan: &[Kept]) -> Result<(), TrustError>;

    /// Whether everything of `recorded` is still there.
    fn is_trusted(&self, recorded: &[Kept]) -> Result<bool, TrustError>;

    /// Put back what is `recorded`, and nothing else. What another changed meanwhile stays, without what
    /// was added for the root.
    fn forget(&self, recorded: &[Kept]) -> Result<(), TrustError>;
}

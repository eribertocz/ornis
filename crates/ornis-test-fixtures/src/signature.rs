//! The signature files of DLV-4.2, as invented test bundles: a JSON object that states the file
//! it signs, by name and SHA-256, and the identity that signed it. No real Sigstore bundle is
//! ever made: the tests of the delivery check read these through a test verifier.

use crate::checksums::sha256_hex;
use serde_json::json;

/// The identity that signs a fixture release: a repository, its release workflow, the reference
/// the workflow ran for, and the numeric identifiers of the repository and of its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    repository: String,
    release_workflow: String,
    reference: Option<String>,
    repository_identifier: u64,
    owner_identifier: u64,
}

impl Signer {
    /// The release workflow of a repository (`https://github.com/<owner>/<name>`), running for the
    /// tag `v<version>` of the release it signs.
    pub fn new(repository: &str, release_workflow: &str, repository_identifier: u64, owner_identifier: u64) -> Self {
        Self {
            repository: repository.to_owned(),
            release_workflow: release_workflow.to_owned(),
            reference: None,
            repository_identifier,
            owner_identifier,
        }
    }

    /// The same workflow running for another reference, such as `refs/heads/main`.
    pub fn with_reference(mut self, reference: &str) -> Self {
        self.reference = Some(reference.to_owned());
        self
    }

    /// The same workflow of a repository with another numeric identifier.
    pub fn with_repository_identifier(mut self, repository_identifier: u64) -> Self {
        self.repository_identifier = repository_identifier;
        self
    }

    /// The subject of the certificate: `<repository>/<workflow>@<reference>`.
    pub(crate) fn subject(&self, version: &str) -> String {
        let reference = self
            .reference
            .clone()
            .unwrap_or_else(|| format!("refs/tags/v{version}"));
        format!("{}/{}@{reference}", self.repository, self.release_workflow)
    }
}

/// A change of the signatures of a fixture release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SignatureChange {
    /// No signature for this file.
    Without(String),
    /// The signature of this file made by another identity.
    SignedBy(String, Signer),
    /// The signature of the first file states the second file as its subject.
    SubjectOf(String, String),
}

/// The test bundle that signs a file of this name and content.
pub(crate) fn bundle(signer: &Signer, version: &str, name: &str, content: &[u8]) -> Vec<u8> {
    let bundle = json!({
        "invented_test_bundle": {
            "subject": {"name": name, "sha256": sha256_hex(content)},
            "signer": {
                "subject": signer.subject(version),
                "repository_identifier": signer.repository_identifier.to_string(),
                "owner_identifier": signer.owner_identifier.to_string(),
            },
        },
    });
    let mut bytes = serde_json::to_vec_pretty(&bundle).unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

//! The signer `ornis` expects of a module's release (DLV-4.3, DLV-14.12, CMP-6).

/// The issuer of every certificate of a release workflow of GitHub Actions (DLV-14.12).
pub const ISSUER: &str = "https://token.actions.githubusercontent.com";
/// The build trigger DLV-14.12 requires: the push of the tag.
pub(crate) const BUILD_TRIGGER: &str = "push";
/// The runner environment DLV-14.12 requires: a runner hosted by GitHub.
pub(crate) const GITHUB_HOSTED: &str = "github-hosted";

/// The identity of one module release, as CMP-6 records it, and the tag of the version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignerPolicy {
    repository: String,
    release_workflow: String,
    version: String,
    repository_identifier: u64,
    owner_identifier: u64,
}

impl SignerPolicy {
    /// The policy of a release: the repository URL (`https://github.com/<owner>/<module>`), the
    /// path of its release workflow, the version of the tag `v<version>`, and the repository
    /// and owner numeric identifiers.
    pub fn new(
        repository: impl Into<String>,
        release_workflow: impl Into<String>,
        version: impl Into<String>,
        repository_identifier: u64,
        owner_identifier: u64,
    ) -> Self {
        Self {
            repository: repository.into(),
            release_workflow: release_workflow.into(),
            version: version.into(),
            repository_identifier,
            owner_identifier,
        }
    }

    /// The issuer the certificate must have.
    pub fn issuer(&self) -> &'static str {
        ISSUER
    }

    /// The subject the certificate must have:
    /// `https://github.com/<owner>/<module>/<release_workflow>@refs/tags/v<version>`.
    pub fn subject(&self) -> String {
        format!(
            "{}/{}@refs/tags/v{}",
            self.repository, self.release_workflow, self.version
        )
    }

    /// The numeric identifier of the repository.
    pub fn repository_identifier(&self) -> u64 {
        self.repository_identifier
    }

    /// The numeric identifier of the owner of the repository.
    pub fn owner_identifier(&self) -> u64 {
        self.owner_identifier
    }
}

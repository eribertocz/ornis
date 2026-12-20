//! The signature of every release file (DLV-4.2 to DLV-4.4): a `<file>.sigstore.json` for every
//! file of DLV-3.2 and DLV-3.3, the checksums file and the sheet included, verified with the
//! identity CMP-6 records for the module and the tag `v<version>`. No other signature counts.

use ornis_compatibility::{Project, identity};
use ornis_findings::{Code, Deliverer, Finding, ReleaseFileName, Rule, Version};
use ornis_release_files::NamedFile;
use ornis_sigstore::{Request, SignerPolicy, Verdict, Verifier};
use std::path::Path;

/// The ending of a signature file (DLV-3.2).
const SIGNATURE_ENDING: &str = ".sigstore.json";

/// The files of one release whose signatures are checked: the module and version of the
/// release, its present files of DLV-3.2 and DLV-3.3, and the present signatures, each by the
/// file it signs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedFiles<'a> {
    /// The module of the release, or `ornis` (DLV-14.16).
    pub module: Deliverer,
    /// The version of the release, whose tag is `v<version>`.
    pub version: &'a Version,
    /// The present files of DLV-3.2 and DLV-3.3 of the release.
    pub files: &'a [NamedFile],
    /// The present `<file>.sigstore.json`, each by the file it signs.
    pub signatures: &'a [NamedFile],
}

/// The signer `ornis` accepts for a release of a module, or of `ornis` itself (DLV-4.3,
/// DLV-14.12, DLV-14.16): the repository, the release workflow and the numeric identifiers CMP-6
/// records, and the tag `v<version>`. `None` while CMP-6 records no release workflow for the
/// module: then no signature is accepted.
pub fn signer_policy(module: Deliverer, version: &Version) -> Option<SignerPolicy> {
    let project = match module {
        Deliverer::Ornis => Project::Ornis,
        Deliverer::Module(module) => Project::Module(module),
    };
    let identity = identity(project);
    let workflow = identity.release_workflow?;
    Some(SignerPolicy::new(
        identity.repository,
        workflow,
        version.as_str(),
        identity.repository_identifier,
        identity.owner_identifier(),
    ))
}

fn signature_name(file: &NamedFile) -> Option<ReleaseFileName> {
    ReleaseFileName::new(format!("{}{SIGNATURE_ENDING}", file.name()))
}

/// The finding of one present signature: verified by `verifier` with the policy of the release;
/// `ORN_DLV_SIGNER_UNEXPECTED` (DLV-4.3) without verifying it when the module has no identity.
fn verified(
    file: &NamedFile,
    bundle: ReleaseFileName,
    policy: Option<&SignerPolicy>,
    directory: &Path,
    trust: &Path,
    verifier: &dyn Verifier,
) -> Option<Finding> {
    let Some(policy) = policy else {
        return Some(Finding::new(Code::SignerUnexpected, Rule::DLV_4_3, bundle));
    };
    let request = Request::new(directory.join(bundle.as_str()), trust, directory.join(file.name()));
    let verdict: Verdict = verifier.verify(&request, policy);
    verdict.finding(bundle)
}

/// The findings of DLV-4.2 to DLV-4.4 for the files of a release in `directory`, verified with
/// the trust directory of DLV-14.10: `ORN_DLV_SIGNATURE_MISSING` naming the expected
/// `<file>.sigstore.json` of every file without one; for every present signature, the finding of
/// its verdict (`ORN_DLV_SIGNATURE_INVALID`, `ORN_DLV_SIGNER_UNEXPECTED`, or
/// `ORN_DLV_CHECK_INCOMPLETE` when the verifier could not run), naming the signature. A signature
/// of another form, or of a file that is not present, is ignored (DLV-4.4).
pub fn signature_findings(
    release: &SignedFiles<'_>,
    directory: &Path,
    trust: &Path,
    verifier: &dyn Verifier,
) -> Vec<Finding> {
    let policy = signer_policy(release.module, release.version);
    let mut findings: Vec<Finding> = release
        .files
        .iter()
        .filter_map(|file| {
            let bundle = signature_name(file)?;
            if release.signatures.contains(file) {
                verified(file, bundle, policy.as_ref(), directory, trust, verifier)
            } else {
                Some(Finding::new(Code::SignatureMissing, Rule::DLV_4_2, bundle))
            }
        })
        .collect();
    findings.sort_by(|left, right| left.file().as_bytes().cmp(right.file().as_bytes()));
    findings
}

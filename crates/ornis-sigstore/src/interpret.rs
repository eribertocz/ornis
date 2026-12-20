//! What a run of the verifier means (TEC-5.3), and the conditions of DLV-14.12 decided from
//! the extensions it returns.

use crate::policy::{BUILD_TRIGGER, GITHUB_HOSTED};
use crate::{SignerPolicy, Verdict};
use serde::Deserialize;

/// The object the verifier writes on standard output.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    result: String,
    extensions: Option<Extensions>,
}

/// The certificate extensions of the signer the verifier returns when the bundle verifies.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Extensions {
    build_trigger: String,
    runner_environment: String,
    source_repository_identifier: String,
    source_repository_owner_identifier: String,
    // Returned by the verifier; DLV-14.12 decides the tag through the subject.
    #[serde(rename = "source_repository_ref")]
    _source_repository_ref: String,
}

/// The verdict of one run of the verifier: its exit status (`None` when it ended without one)
/// and its standard output. Exit 0 is verified only when its extensions meet the policy;
/// exit 1 is the result it gives; anything else is incomplete.
pub fn interpret(exit_status: Option<i32>, stdout: &[u8], policy: &SignerPolicy) -> Verdict {
    let Ok(output) = serde_json::from_slice::<Output>(stdout) else {
        return Verdict::Incomplete;
    };
    match (exit_status, output.result.as_str(), output.extensions) {
        (Some(0), "verified", Some(extensions)) => signer_verdict(&extensions, policy),
        (Some(1), "signature_invalid", None) => Verdict::SignatureInvalid,
        (Some(1), "signer_unexpected", None) => Verdict::SignerUnexpected,
        _ => Verdict::Incomplete,
    }
}

/// The conditions of DLV-14.12 the verifier leaves to `ornis`: the build trigger `push`, a
/// runner hosted by GitHub, and the identifiers CMP-6 records.
fn signer_verdict(extensions: &Extensions, policy: &SignerPolicy) -> Verdict {
    let expected = extensions.build_trigger == BUILD_TRIGGER
        && extensions.runner_environment == GITHUB_HOSTED
        && extensions.source_repository_identifier == policy.repository_identifier().to_string()
        && extensions.source_repository_owner_identifier == policy.owner_identifier().to_string();
    if expected {
        Verdict::Verified
    } else {
        Verdict::SignerUnexpected
    }
}

//! The verdict of a run of the verifier (TEC-5.3) and the conditions of DLV-14.12 decided from
//! its extensions.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::{Code, ReleaseFileName};
use ornis_sigstore::{SignerPolicy, Verdict, interpret};

const REPOSITORY_IDENTIFIER: u64 = 1_464_808_678;
const OWNER_IDENTIFIER: u64 = 63_833_131;

fn policy() -> SignerPolicy {
    SignerPolicy::new(
        "https://github.com/invented-owner/invented-module",
        ".github/workflows/release.yml",
        "1.2.3",
        REPOSITORY_IDENTIFIER,
        OWNER_IDENTIFIER,
    )
}

/// The object of a verified bundle with these extensions.
fn verified(trigger: &str, runner: &str, repository: u64, owner: u64) -> Vec<u8> {
    format!(
        "{{\"result\":\"verified\",\"extensions\":{{\"build_trigger\":\"{trigger}\",\
         \"runner_environment\":\"{runner}\",\"source_repository_identifier\":\"{repository}\",\
         \"source_repository_owner_identifier\":\"{owner}\",\"source_repository_ref\":\"refs/tags/v1.2.3\"}}}}\n"
    )
    .into_bytes()
}

#[test]
fn dlv_14_12_a_bundle_of_the_release_workflow_pushed_on_a_github_hosted_runner_is_verified() {
    let stdout = verified("push", "github-hosted", REPOSITORY_IDENTIFIER, OWNER_IDENTIFIER);
    assert_eq!(interpret(Some(0), &stdout, &policy()), Verdict::Verified);
}

#[test]
fn dlv_14_12_case_13_a_repository_with_another_numeric_identifier_is_signer_unexpected() {
    let stdout = verified("push", "github-hosted", 1_000_001, OWNER_IDENTIFIER);
    assert_eq!(interpret(Some(0), &stdout, &policy()), Verdict::SignerUnexpected);
}

#[test]
fn dlv_14_12_an_owner_with_another_numeric_identifier_is_signer_unexpected() {
    let stdout = verified("push", "github-hosted", REPOSITORY_IDENTIFIER, 2_000_002);
    assert_eq!(interpret(Some(0), &stdout, &policy()), Verdict::SignerUnexpected);
}

#[test]
fn dlv_14_12_a_trigger_other_than_push_is_signer_unexpected() {
    let stdout = verified(
        "workflow_dispatch",
        "github-hosted",
        REPOSITORY_IDENTIFIER,
        OWNER_IDENTIFIER,
    );
    assert_eq!(interpret(Some(0), &stdout, &policy()), Verdict::SignerUnexpected);
}

#[test]
fn dlv_14_12_a_self_hosted_runner_is_signer_unexpected() {
    let stdout = verified("push", "self-hosted", REPOSITORY_IDENTIFIER, OWNER_IDENTIFIER);
    assert_eq!(interpret(Some(0), &stdout, &policy()), Verdict::SignerUnexpected);
}

#[test]
fn dlv_14_12_the_expected_issuer_and_subject_are_those_of_the_tag() {
    assert_eq!(policy().issuer(), "https://token.actions.githubusercontent.com");
    assert_eq!(
        policy().subject(),
        "https://github.com/invented-owner/invented-module/.github/workflows/release.yml@refs/tags/v1.2.3"
    );
}

#[test]
fn tec_5_3_exit_1_gives_the_result_of_the_verifier() {
    let invalid = b"{\"result\":\"signature_invalid\"}\n";
    let unexpected = b"{\"result\":\"signer_unexpected\"}\n";
    assert_eq!(interpret(Some(1), invalid, &policy()), Verdict::SignatureInvalid);
    assert_eq!(interpret(Some(1), unexpected, &policy()), Verdict::SignerUnexpected);
}

#[test]
fn tec_5_3_exit_2_or_an_output_that_disagrees_with_the_exit_is_incomplete() {
    let verified = verified("push", "github-hosted", REPOSITORY_IDENTIFIER, OWNER_IDENTIFIER);
    let cases: [(Option<i32>, &[u8]); 7] = [
        (Some(2), b"{}\n"),
        (None, b""),
        (Some(0), b"{\"result\":\"verified\"}\n"),
        (Some(0), b"{\"result\":\"signature_invalid\"}\n"),
        (Some(1), &verified),
        (Some(0), b"not json"),
        (Some(3), b"{\"result\":\"signature_invalid\"}\n"),
    ];
    for (status, stdout) in cases {
        assert_eq!(interpret(status, stdout, &policy()), Verdict::Incomplete, "{status:?}");
    }
}

#[test]
fn tec_5_3_each_verdict_maps_to_its_finding() {
    let file = ReleaseFileName::new("invented-module-1.2.3.sheet.json").expect("the name is not empty");
    assert_eq!(Verdict::Verified.finding(file.clone()), None);
    for (verdict, code, rule) in [
        (Verdict::SignatureInvalid, Code::SignatureInvalid, "DLV-4.2"),
        (Verdict::SignerUnexpected, Code::SignerUnexpected, "DLV-4.3"),
        (Verdict::Incomplete, Code::CheckIncomplete, "DLV-14.7"),
    ] {
        let finding = verdict.finding(file.clone()).expect("a rejection has a finding");
        assert_eq!(
            (finding.code(), finding.rule().as_str(), finding.file()),
            (code, rule, file.as_str())
        );
    }
}

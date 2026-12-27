//! The signature of every release file (DLV-4.2 to DLV-4.4), with the test case 13 of
//! `spec/delivery/check.md` and the cases 10 to 13 of `spec/delivery/contract.md`, on fixture
//! releases signed with the test signing helper and read by the test verifier.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_delivery_check::{SignedFiles, signature_findings, signer_policy};
use ornis_findings::{Code, Deliverer, Finding, Module, Version};
use ornis_test_fixtures::{Platform, Release, ReleaseFiles};
use std::path::Path;
use support::{TestVerifier, accipiter_signer, classified, written};

/// The findings of the signatures of a fixture release, by code, rule and file.
fn check(name: &str, release: Release, verifier: &TestVerifier) -> (ReleaseFiles, Vec<(Code, String, String)>) {
    let (directory, files) = written(name, release);
    let (release_files, signatures) = classified(&files);
    let module = release_files.first().expect("a release file").module();
    let version = Version::parse(files.version()).expect("a version");
    let signed = SignedFiles {
        module,
        version: &version,
        files: &release_files,
        signatures: &signatures,
    };
    let findings = signature_findings(&signed, &directory, &directory.join("trust"), verifier);
    (files, findings.iter().map(parts).collect())
}

fn parts(finding: &Finding) -> (Code, String, String) {
    (
        finding.code(),
        finding.rule().as_str().to_owned(),
        finding.file().to_owned(),
    )
}

fn signed_service() -> Release {
    Release::service()
        .with_image(Platform::LinuxX64)
        .signed_by(accipiter_signer())
}

fn bundle(name: &str) -> String {
    format!("{name}.sigstore.json")
}

#[test]
fn dlv_4_2_a_release_signed_by_its_identity_has_no_finding() {
    let verifier = TestVerifier::default();
    let (files, findings) = check("signed", signed_service(), &verifier);
    assert_eq!(findings, []);
    let requests = verifier.requests.borrow();
    assert_eq!(requests.len(), 11, "every file of DLV-3.2 and DLV-3.3 is verified");
    let subject = "https://github.com/eribertocz/accipiter/.github/workflows/release.yml@refs/tags/v0.9.0";
    assert!(requests.iter().all(|(_, policy)| policy == subject));
    let names: Vec<&str> = requests
        .iter()
        .filter_map(|(request, _)| request.file().file_name()?.to_str())
        .collect();
    assert!(names.contains(&files.sheet_name().as_str()));
    assert!(names.contains(&files.checksums_name().as_str()));
}

#[test]
fn dlv_4_2_contract_case_10_an_archive_without_its_signature() {
    let archive = Release::service()
        .build()
        .expect("a release")
        .archive_name(Platform::WindowsX64);
    let verifier = TestVerifier::default();
    let (_, findings) = check("missing", signed_service().without_signature(&archive), &verifier);
    assert_eq!(
        findings,
        [(Code::SignatureMissing, "DLV-4.2".to_owned(), bundle(&archive))]
    );
}

#[test]
fn dlv_4_2_the_sheet_and_the_checksums_need_their_signature() {
    let files = Release::service().build().expect("a release");
    let release = signed_service()
        .without_signature(&files.sheet_name())
        .without_signature(&files.checksums_name());
    let (_, findings) = check("sheet-and-checksums", release, &TestVerifier::default());
    assert_eq!(
        findings,
        [
            (
                Code::SignatureMissing,
                "DLV-4.2".to_owned(),
                bundle(&files.sheet_name())
            ),
            (
                Code::SignatureMissing,
                "DLV-4.2".to_owned(),
                bundle(&files.checksums_name())
            ),
        ]
    );
}

#[test]
fn dlv_4_2_contract_case_12_a_bundle_whose_subject_is_another_file() {
    let files = Release::service().build().expect("a release");
    let (archive, bill) = (
        files.archive_name(Platform::LinuxX64),
        files.bill_name(Platform::LinuxX64),
    );
    let release = signed_service().with_signature_subject_of(&archive, &bill);
    let (_, findings) = check("subject", release, &TestVerifier::default());
    assert_eq!(
        findings,
        [(Code::SignatureInvalid, "DLV-4.2".to_owned(), bundle(&archive))]
    );
}

#[test]
fn dlv_4_2_check_case_13_a_bundle_signed_from_a_branch_or_another_repository() {
    let files = Release::service().build().expect("a release");
    let (archive, bill) = (
        files.archive_name(Platform::MacosArm64),
        files.bill_name(Platform::MacosArm64),
    );
    let release = signed_service()
        .with_signature_signed_by(&archive, accipiter_signer().with_reference("refs/heads/main"))
        .with_signature_signed_by(&bill, accipiter_signer().with_repository_identifier(1_472_577_653));
    let (_, findings) = check("case-13", release, &TestVerifier::default());
    assert_eq!(
        findings,
        [
            (Code::SignerUnexpected, "DLV-4.3".to_owned(), bundle(&bill)),
            (Code::SignerUnexpected, "DLV-4.3".to_owned(), bundle(&archive)),
        ]
    );
}

#[test]
fn dlv_4_3_contract_case_11_a_bundle_signed_by_another_repository() {
    let files = Release::service().build().expect("a release");
    let sheet = files.sheet_name();
    let other = ornis_test_fixtures::Signer::new(
        "https://github.com/eribertocz/ceyx",
        ".github/workflows/release.yml",
        1_486_249_629,
        63_833_131,
    );
    let (_, findings) = check(
        "another-repository",
        signed_service().with_signature_signed_by(&sheet, other),
        &TestVerifier::default(),
    );
    assert_eq!(
        findings,
        [(Code::SignerUnexpected, "DLV-4.3".to_owned(), bundle(&sheet))]
    );
}

#[test]
fn dlv_4_3_contract_case_13_a_bundle_signed_for_the_tag_v0_4_0_on_a_release_0_4_1() {
    let release = Release::service()
        .with_version("0.4.1")
        .signed_by(accipiter_signer().with_reference("refs/tags/v0.4.0"));
    let (files, findings) = check("tag", release, &TestVerifier::default());
    assert_eq!(findings.len(), 10);
    assert!(
        findings
            .iter()
            .all(|(code, rule, _)| *code == Code::SignerUnexpected && rule == "DLV-4.3")
    );
    assert!(findings.contains(&(
        Code::SignerUnexpected,
        "DLV-4.3".to_owned(),
        bundle(&files.sheet_name())
    )));
}

#[test]
fn dlv_4_3_the_identity_is_the_one_cmp_6_records() {
    let version = Version::parse("0.6.0").expect("a version");
    let policy = signer_policy(Deliverer::Module(Module::Ceyx), &version).expect("Ceyx has a release workflow");
    assert_eq!(
        policy.subject(),
        "https://github.com/eribertocz/ceyx/.github/workflows/release.yml@refs/tags/v0.6.0"
    );
    assert_eq!(policy.repository_identifier(), 1_486_249_629);
    assert_eq!(policy.owner_identifier(), 63_833_131);
}

#[test]
fn dlv_14_16_the_release_of_ornis_is_signed_by_the_identity_of_ornis() {
    let version = Version::parse("0.1.0").expect("a version");
    let policy = signer_policy(Deliverer::Ornis, &version).expect("ornis has a release workflow");
    assert_eq!(
        policy.subject(),
        "https://github.com/eribertocz/ornis/.github/workflows/release.yml@refs/tags/v0.1.0"
    );
    assert_eq!(policy.repository_identifier(), 1_472_578_545);
}

/// A signer of Menura, from the given workflow of its repository.
fn menura_signer(release_workflow: &str) -> ornis_test_fixtures::Signer {
    ornis_test_fixtures::Signer::new(
        "https://github.com/eribertocz/menura",
        release_workflow,
        1_459_400_766,
        63_833_131,
    )
}

#[test]
fn dlv_4_3_a_menura_signature_from_release_distribution_on_its_tag_is_accepted() {
    let signer = menura_signer(".github/workflows/release-distribution.yml");
    let verifier = TestVerifier::default();
    let (_, findings) = check("menura-distribution", Release::tool().signed_by(signer), &verifier);
    assert_eq!(findings, []);
    let requests = verifier.requests.borrow();
    assert!(!requests.is_empty());
    let subject = "https://github.com/eribertocz/menura/.github/workflows/release-distribution.yml@refs/tags/v1.7.0";
    assert!(requests.iter().all(|(_, policy)| policy == subject));
}

#[test]
fn dlv_4_3_a_menura_signature_from_release_yml_is_rejected() {
    let signer = menura_signer(".github/workflows/release.yml");
    let (_, findings) = check(
        "menura-release",
        Release::tool().signed_by(signer),
        &TestVerifier::default(),
    );
    assert_eq!(findings.len(), 10);
    assert!(
        findings
            .iter()
            .all(|(code, rule, _)| *code == Code::SignerUnexpected && rule == "DLV-4.3")
    );
}

/// A release of Nucifraga, signed by the given workflow of its repository.
fn nucifraga_release(release_workflow: &str, reference: Option<&str>) -> Release {
    let signer = ornis_test_fixtures::Signer::new(
        "https://github.com/eribertocz/nucifraga",
        release_workflow,
        1_486_250_199,
        63_833_131,
    );
    let signer = match reference {
        Some(reference) => signer.with_reference(reference),
        None => signer,
    };
    Release::service()
        .with_module("nucifraga")
        .with_version("0.1.0")
        .signed_by(signer)
}

/// Every file of the release has a signature of another identity than the one CMP-6 records.
fn assert_every_signer_is_unexpected(name: &str, release: Release) {
    let (_, findings) = check(name, release, &TestVerifier::default());
    assert_eq!(findings.len(), 10);
    assert!(
        findings
            .iter()
            .all(|(code, rule, _)| *code == Code::SignerUnexpected && rule == "DLV-4.3")
    );
}

#[test]
fn dlv_4_3_a_nucifraga_signature_from_release_yml_on_its_tag_is_accepted() {
    let release = nucifraga_release(".github/workflows/release.yml", None);
    let verifier = TestVerifier::default();
    let (_, findings) = check("nucifraga-release", release, &verifier);
    assert_eq!(findings, []);
    let requests = verifier.requests.borrow();
    assert_eq!(requests.len(), 10);
    let subject = "https://github.com/eribertocz/nucifraga/.github/workflows/release.yml@refs/tags/v0.1.0";
    assert!(requests.iter().all(|(_, policy)| policy == subject));
}

#[test]
fn dlv_4_3_a_nucifraga_signature_from_another_workflow_is_rejected() {
    let release = nucifraga_release(".github/workflows/ci.yml", None);
    assert_every_signer_is_unexpected("nucifraga-workflow", release);
}

#[test]
fn dlv_4_3_a_nucifraga_signature_from_a_branch_is_rejected() {
    let release = nucifraga_release(".github/workflows/release.yml", Some("refs/heads/main"));
    assert_every_signer_is_unexpected("nucifraga-branch", release);
}

#[test]
fn dlv_4_4_no_other_signature_counts() {
    let files = Release::service().build().expect("a release");
    let archive = files.archive_name(Platform::LinuxX64);
    let release = signed_service()
        .without_signature(&archive)
        .with_attached_file(&format!("{archive}.sig"), b"an invented detached signature")
        .with_attached_file(&format!("{archive}.asc"), b"an invented key signature")
        .with_attached_file(&format!("{archive}.intoto.jsonl"), b"an invented attestation");
    let verifier = TestVerifier::default();
    let (_, findings) = check("other-signatures", release, &verifier);
    assert_eq!(
        findings,
        [(Code::SignatureMissing, "DLV-4.2".to_owned(), bundle(&archive))]
    );
    assert_eq!(verifier.requests.borrow().len(), 10);
}

#[test]
fn dlv_4_4_a_signature_of_a_file_that_is_not_present_is_ignored() {
    let files = Release::service().build().expect("a release");
    let bill = files.bill_name(Platform::MacosX64);
    let verifier = TestVerifier::default();
    let (_, findings) = check("orphan", signed_service().without_file(&bill), &verifier);
    assert_eq!(findings, []);
    assert!(
        verifier
            .requests
            .borrow()
            .iter()
            .all(|(request, _)| !request.file().ends_with(Path::new(&bill)))
    );
}

#[test]
fn dlv_14_7_a_verifier_that_cannot_run_leaves_the_check_incomplete() {
    let (_, findings) = check("unable", signed_service(), &TestVerifier::unable());
    assert_eq!(findings.len(), 11);
    assert!(
        findings
            .iter()
            .all(|(code, rule, _)| *code == Code::CheckIncomplete && rule == "DLV-14.7")
    );
}

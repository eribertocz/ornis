//! One image in the index of a layout (DLV-3.8), with the test case 7r of
//! `spec/delivery/contract.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_findings::Finding;
use ornis_release_files::Sha256;
use ornis_test_fixtures::ImageDocument;
use support::{LINUX, assert_release_mismatch, findings_of, release};

/// A descriptor of the index, of a manifest that is not in the archive.
fn other_manifest(platform: &str) -> String {
    let digest = Sha256::of(b"another manifest").to_hex();
    let media_type = "application/vnd.oci.image.manifest.v1+json";
    format!(r#"{{"mediaType":"{media_type}","digest":"sha256:{digest}","size":9{platform}}}"#)
}

#[test]
fn dlv_3_8_case_7r_one_image_in_the_index() {
    let platform =
        |os: &str, architecture: &str| format!(r#","platform":{{"architecture":"{architecture}","os":"{os}"}}"#);
    let with = |other: &str, is_first: bool| {
        let (text, by) = if is_first {
            ("\"manifests\":[", format!("\"manifests\":[{other},"))
        } else {
            ("}]", format!("}},{other}]"))
        };
        release(&[]).with_image_document_text(LINUX, ImageDocument::Index, text, &by)
    };
    for is_first in [true, false] {
        for other in [
            platform("linux", "amd64"),
            platform("linux", "arm64"),
            platform("unknown", "amd64"),
            platform("linux", "unknown"),
            String::new(),
        ] {
            assert_release_mismatch(&with(&other_manifest(&other), is_first), &other);
        }
        let annotations = r#","annotations":{"vnd.docker.reference.type":"attestation-manifest"}"#;
        let attestation = other_manifest(&(platform("unknown", "unknown") + annotations));
        assert_eq!(findings_of(&with(&attestation, is_first)), Vec::<Finding>::new());
        let two = format!("{attestation},{attestation}");
        assert_eq!(findings_of(&with(&two, is_first)), Vec::<Finding>::new());
    }
    // The only manifest of the other images of these tests has no platform; here it has one.
    let own = platform("linux", "amd64") + ",\"digest\":";
    let named = release(&[]).with_image_document_text(LINUX, ImageDocument::Index, ",\"digest\":", &own);
    assert_eq!(findings_of(&named), Vec::<Finding>::new());
}

//! The root offered to other devices (NET-2.4, PRT-4.1): its address, its QR code and its
//! fingerprint.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_authority::{fingerprint_text, root_address, root_qr_code_svg, sha256_fingerprint};
use ornis_names::InstallationName;
use qrcode::QrCode;
use qrcode::render::svg;
use support::authority;

fn office() -> InstallationName {
    InstallationName::parse("office").expect("a valid name")
}

#[test]
fn net_2_4_the_fingerprint_is_the_sha_256_of_the_root_certificate() {
    let authority = authority();
    let fingerprint = sha256_fingerprint(&authority.root);
    let expected = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, authority.root.der());
    assert_eq!(fingerprint.as_slice(), expected.as_ref());
    assert_ne!(sha256_fingerprint(authority.intermediate.certificate()), fingerprint);
}

#[test]
fn net_2_4_the_fingerprint_is_written_as_upper_case_pairs_separated_by_colons() {
    let mut fingerprint = [0_u8; 32];
    fingerprint[0] = 0xAB;
    fingerprint[1] = 0x0c;
    fingerprint[31] = 0xff;
    let text = fingerprint_text(&fingerprint);
    assert_eq!(text.len(), 95);
    assert!(text.starts_with("AB:0C:00:"));
    assert!(text.ends_with(":00:FF"));
    let pairs: Vec<&str> = text.split(':').collect();
    assert_eq!(pairs.len(), 32);
    assert!(
        pairs
            .iter()
            .all(|pair| pair.len() == 2 && pair.chars().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase()))
    );
}

#[test]
fn net_2_4_prt_4_1_the_root_is_served_at_the_root_address_of_ceyx_name() {
    assert_eq!(root_address(&office()), "http://office.local/root");
}

#[test]
fn net_2_4_the_qr_code_holds_only_the_address_of_the_root() {
    let expected = QrCode::new(b"http://office.local/root").expect("a code");
    let expected = expected.render::<svg::Color<'_>>().quiet_zone(true).build();
    let drawn = root_qr_code_svg(&office()).expect("a QR code");
    assert_eq!(drawn, expected);
    assert!(drawn.contains("<svg"));
    assert_eq!(
        root_qr_code_svg(&office()).expect("a QR code"),
        drawn,
        "the same input gives the same image"
    );
}

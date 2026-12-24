//! A leaf from a request (PRC-5.7, NET-2.3): the helper signs one name of the installation, and nothing
//! else that a request may ask for.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_authority::{AuthorityError, AuthorityLifetimes, Intermediate, LeafRequest, create_authority};
use ornis_clock::{Clock, FixedClock};
use ornis_names::{InstallationName, ServiceName};
use rcgen::{
    CertificateParams, CustomExtension, DnType, IsCa, KeyPair, PKCS_ECDSA_P256_SHA256, PKCS_ECDSA_P384_SHA384,
    PKCS_ED25519, SanType,
};
use std::time::Duration;

const NOW: u64 = 1_800_000_000;

fn installation(name: &str) -> InstallationName {
    InstallationName::parse(name).expect("a name")
}

fn intermediate() -> Intermediate {
    let clock = FixedClock::at_unix_seconds(NOW);
    let authority = create_authority(&installation("office"), AuthorityLifetimes::INSTALLATION, &clock);
    authority.expect("created").intermediate
}

/// A request for `names`, changed by `change`, with a new key.
fn request(names: &[&str], change: impl FnOnce(&mut CertificateParams)) -> String {
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let mut params = CertificateParams::new(names).expect("parameters");
    change(&mut params);
    let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).expect("a key");
    params.serialize_request(&key).expect("a request").pem().expect("PEM")
}

#[test]
fn prc_5_7_and_net_2_7_each_name_of_the_installation_is_signed_for_the_key_that_asks() {
    let (intermediate, clock) = (intermediate(), FixedClock::at_unix_seconds(NOW));
    for name in ServiceName::all(&installation("office")) {
        let asked = LeafRequest::new(&name).expect("a request");
        let (leaf, chain) = intermediate.sign_request(&asked.request, &clock).expect("signed");
        assert_eq!(leaf.validity().life(), Duration::from_secs(30 * 24 * 60 * 60));
        assert_eq!(leaf.validity().not_before, clock.now() - Duration::from_secs(300));
        assert_eq!(chain, format!("{}{}", leaf.pem(), intermediate.certificate().pem()));
        // The leaf holds the public half of the key that asked, and serves with it.
        let key = KeyPair::from_pem(asked.key.expose_pem()).expect("a key");
        let public = key.public_key_raw();
        assert!(leaf.der().windows(public.len()).any(|window| window == public));
        assert!(!asked.request.contains("PRIVATE") && !format!("{asked:?}").contains("PRIVATE"));
    }
}

#[test]
fn net_2_3_case_2e_and_prc_5_3_case_20_no_other_name_is_signed() {
    let (intermediate, clock) = (intermediate(), FixedClock::at_unix_seconds(NOW));
    let sign = |request: &str| intermediate.sign_request(request, &clock).map(drop);
    for name in [
        "x.office.local",
        "www.office-id.local",
        "office.local.",
        "OFFICE.local",
        "*.office.local",
        "*.local",
        "local",
        "other.local",
        "office-admin2.local",
        "office.example.com",
        "example.com",
        "office.local\u{0}.example.com",
    ] {
        let Ok(params) = CertificateParams::new(vec![name.to_owned()]) else {
            continue;
        };
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).expect("a key");
        let asked = params.serialize_request(&key).expect("a request").pem().expect("PEM");
        assert_eq!(sign(&asked), Err(AuthorityError::NameOutsideInstallation), "{name}");
    }
    // An address, a mail address, two names, and none.
    for asked in [
        request(&["192.168.1.7"], |_| {}),
        request(&["office.local", "example.com"], |_| {}),
        request(&["office.local", "office-id.local"], |_| {}),
        request(&[], |_| {}),
        request(&[], |params| {
            params.subject_alt_names = vec![SanType::Rfc822Name("a@office.local".try_into().expect("text"))];
        }),
    ] {
        assert_eq!(sign(&asked), Err(AuthorityError::RequestRefused));
    }
}

#[test]
fn prc_5_3_case_20_nothing_but_a_leaf_is_signed_whatever_the_request_says() {
    let (intermediate, clock) = (intermediate(), FixedClock::at_unix_seconds(NOW));
    let refused = |request: &str| intermediate.sign_request(request, &clock).err();
    let not_a_leaf = [
        request(&["office.local"], |params| {
            params.is_ca = IsCa::Ca(rcgen::BasicConstraints::Unconstrained)
        }),
        request(&["office.local"], |params| {
            params.custom_extensions = vec![CustomExtension::from_oid_content(&[2, 5, 29, 99], vec![5, 0])];
        }),
    ];
    for asked in &not_a_leaf {
        // rcgen leaves some of it out of a request: then it is a plain one, and only a leaf comes back.
        if let Ok((leaf, _)) = intermediate.sign_request(asked, &clock) {
            let authority_bit = [0x30, 0x03, 0x01, 0x01, 0xFF];
            assert!(!leaf.der().windows(5).any(|window| window == authority_bit));
        }
    }
    // The subject says another name: only the one that was checked is written.
    let named = request(&["office.local"], |params| {
        params.distinguished_name.push(DnType::CommonName, "example.com");
    });
    if let Ok((leaf, _)) = intermediate.sign_request(&named, &clock) {
        assert!(!leaf.der().windows(11).any(|window| window == b"example.com"));
    }
    // Another kind of key, and what is no request at all.
    for algorithm in [&PKCS_ECDSA_P384_SHA384, &PKCS_ED25519] {
        let key = KeyPair::generate_for(algorithm).expect("a key");
        let params = CertificateParams::new(vec!["office.local".to_owned()]).expect("parameters");
        let asked = params.serialize_request(&key).expect("a request").pem().expect("PEM");
        assert_eq!(refused(&asked), Some(AuthorityError::RequestRefused));
    }
    let whole = request(&["office.local"], |_| {});
    for wrong in [
        String::new(),
        "x".repeat(10_000),
        intermediate.certificate().pem().to_owned(),
        "\0".into(),
    ] {
        assert_eq!(refused(&wrong), Some(AuthorityError::RequestRefused));
    }
    for cut in (0..whole.len() - 40).step_by(7) {
        assert_eq!(refused(&whole[..cut]), Some(AuthorityError::RequestRefused));
    }
}

#[test]
fn prc_5_7_a_request_that_its_key_did_not_sign_is_refused() {
    let (intermediate, clock) = (intermediate(), FixedClock::at_unix_seconds(NOW));
    let asked = request(&["office.local"], |_| {});
    let der = pem_to_der(&asked);
    for position in 0..der.len() {
        let mut changed = der.clone();
        changed[position] ^= 1;
        let signed = intermediate.sign_request(&der_to_pem(&changed), &clock);
        assert!(signed.is_err(), "the byte {position}");
    }
    assert!(intermediate.sign_request(&der_to_pem(&der), &clock).is_ok());
}

/// The bytes of `pem`, with the tool that reads any PEM.
fn pem_to_der(pem: &str) -> Vec<u8> {
    use rustls_pki_types::{CertificateSigningRequestDer, pem::PemObject};
    CertificateSigningRequestDer::from_pem_slice(pem.as_bytes())
        .expect("PEM")
        .to_vec()
}

fn der_to_pem(der: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for group in der.chunks(3) {
        let bits = group.iter().fold(0u32, |bits, byte| bits << 8 | u32::from(*byte)) << (8 * (3 - group.len()));
        for place in 0..4 {
            let letter = char::from(LETTERS[(bits >> (18 - 6 * place) & 63) as usize]);
            text.push(if place <= group.len() { letter } else { '=' });
        }
    }
    format!("-----BEGIN CERTIFICATE REQUEST-----\n{text}\n-----END CERTIFICATE REQUEST-----\n")
}

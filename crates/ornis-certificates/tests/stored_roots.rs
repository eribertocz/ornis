//! What decides for the updater asks nothing outside of this computer, whatever the certificate says (ARC-1.2).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_certificates::{StoredRoots, TrustedRoots};
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::time::Duration;
use support::{Authority, now};

/// Whoever connects to `listener` until now, or in a moment.
fn is_reached(listener: &TcpListener) -> bool {
    listener.set_nonblocking(true).expect("a socket");
    (0..20).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        listener.accept().is_ok()
    })
}

#[test]
fn arc_1_2_the_addresses_inside_a_certificate_are_never_opened_by_what_the_updater_decides_with() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("http://{}/", listener.local_addr().expect("an address"));
    let company = Authority::root("A company");
    let intermediate = company.intermediate("Its intermediate");
    let leaf = intermediate.leaf_that_asks("ornis.example.com", &address);
    let leaf = CertificateDer::from_pem_slice(leaf.as_bytes()).expect("a certificate");
    // With its chain, and without it, when a verifier would look for the issuer.
    let whole = [intermediate.der.clone(), company.der.clone()].map(CertificateDer::from);
    for others in [&whole[..], &[]] {
        match StoredRoots.path(&leaf, others, now()) {
            Ok(way) => assert_eq!(way, None),
            // macOS gives its roots only through its verifier, which asks outside: it is not asked.
            Err(error) => assert!(cfg!(target_os = "macos") && error.kind() == ErrorKind::Unsupported),
        }
    }
    assert!(!is_reached(&listener));
}

//! The server of the test of the browsers (NET-2.5): a connection that says nothing leaves no other waiting.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/pages.rs"]
mod pages;

use pages::Pages;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

/// Ask `pages` for `/page`, trusting `roots`; what it answers.
fn ask(pages: &Pages, roots: RootCertStore) -> std::io::Result<String> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
    let tls = tls
        .expect("versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from("office.example").expect("a name");
    let connection = TcpStream::connect(pages.address)?;
    connection.set_read_timeout(Some(Duration::from_secs(20)))?;
    let session = ClientConnection::new(Arc::new(tls), name).expect("a connection");
    let mut stream = StreamOwned::new(session, connection);
    stream.write_all(b"GET /page HTTP/1.1\r\nHost: office.example\r\n\r\n")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    Ok(answer)
}

#[test]
fn net_2_5_the_server_of_the_browsers_attends_who_asks_beside_a_connection_that_says_nothing() {
    let made = rcgen::generate_simple_self_signed(vec!["office.example".to_owned()]).expect("a certificate");
    let pages = Pages::serve(0, &made.cert.pem(), &made.signing_key.serialize_pem());
    let _idle = TcpStream::connect(pages.address).expect("connected");
    // Who does not trust the certificate asks for no page.
    ask(&pages, RootCertStore::empty()).expect_err("not trusted");
    assert!(!pages.was_asked_for("page"), "{:?}", pages.said());
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(made.cert.der().to_vec()))
        .expect("a root");
    let answer = ask(&pages, roots).expect("answered");
    assert!(answer.ends_with("\r\n\r\nok"), "{answer}");
    assert!(
        pages.was_asked_for("page") && !pages.was_asked_for("pag"),
        "{:?}",
        pages.said()
    );
}

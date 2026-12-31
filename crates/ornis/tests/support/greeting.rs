//! A console that listens at a free port of this computer: its certificate, and how a browser reaches it.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::console::Listen;
use rustls::{ClientConfig, RootCertStore};
use rustls_pki_types::{CertificateDer, ServerName};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

/// An address that somebody may know already.
pub type Known = Arc<Mutex<Option<SocketAddr>>>;

/// Give the console of `host`, whose secrets are in `secrets`, a new certificate.
pub fn certify(secrets: &Path, host: &str) -> CertificateDer<'static> {
    let made = rcgen::generate_simple_self_signed([host.to_owned()]).expect("a certificate");
    let write = |name: &str, text: String| std::fs::write(secrets.join(name), text).expect("written");
    write("console.tls.key", made.signing_key.serialize_pem());
    write("console.tls.certificate", made.cert.pem());
    made.cert.der().clone()
}

/// Listen at a free port, whatever address is asked for: the address that was `asked`, and the one that is `there`.
pub fn listen(asked: &Known, there: &Known) -> Listen {
    let (asked, there) = (asked.clone(), there.clone());
    Arc::new(move |address| {
        *asked.lock().expect("no panic") = Some(address);
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        *there.lock().expect("no panic") = Some(listener.local_addr()?);
        Ok(listener)
    })
}

/// A connection to the console of `host` at `address`, when it is there with the certificate `trusted`.
pub async fn connect(
    address: SocketAddr,
    host: &'static str,
    trusted: &CertificateDer<'static>,
) -> Option<TlsStream<TcpStream>> {
    let mut roots = RootCertStore::empty();
    roots.add(trusted.clone()).expect("a root");
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let client = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
    let client = client
        .expect("versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connection = TcpStream::connect(address).await.ok()?;
    let name = ServerName::try_from(host).expect("a name");
    TlsConnector::from(Arc::new(client))
        .connect(name, connection)
        .await
        .ok()
}

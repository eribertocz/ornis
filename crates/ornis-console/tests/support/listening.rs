//! A console of the tests that listens, and how a browser reaches it.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use crate::support::{Bench, Browser};
use ornis_console::{Limits, serve};
use rustls::pki_types::{PrivateKeyDer, ServerName};
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

pub const NAME: &str = "admin.acme.example";
pub const PATIENCE: Duration = Duration::from_millis(1500);
pub const LONG: Duration = Duration::from_secs(10);
pub const LIMITS: Limits = Limits {
    connections: 6,
    of_one_address: 4,
    patience: PATIENCE,
    kept: 0,
    of_an_unknown: 4,
    unknown: LONG,
};

/// A console that listens, and how a browser reaches it.
pub struct Listening {
    pub bench: Bench,
    pub address: std::net::SocketAddr,
    pub connector: TlsConnector,
    _tls: tokio::sync::watch::Sender<Arc<ServerConfig>>,
}

pub async fn listening(limits: Limits) -> Listening {
    listening_with(Bench::new(), limits).await
}

pub async fn listening_with(bench: Bench, limits: Limits) -> Listening {
    let made = rcgen::generate_simple_self_signed([NAME.to_owned()]).expect("a certificate");
    let key = PrivateKeyDer::try_from(made.signing_key.serialize_der()).expect("a key");
    let certificate = made.cert.der().clone();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let server = ServerConfig::builder_with_provider(provider.clone()).with_safe_default_protocol_versions();
    let server = server.expect("the versions").with_no_client_auth();
    let server = server
        .with_single_cert(vec![certificate.clone()], key)
        .expect("both fit");
    let mut roots = RootCertStore::empty();
    roots.add(certificate).expect("a root");
    let client = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
    let client = client
        .expect("the versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    let (sender, receiver) = tokio::sync::watch::channel(Arc::new(server));
    tokio::spawn(serve(bench.console.clone(), listener, receiver, limits));
    Listening {
        bench,
        address,
        connector: TlsConnector::from(Arc::new(client)),
        _tls: sender,
    }
}

impl Listening {
    pub async fn connect(&self) -> TlsStream<TcpStream> {
        let connection = TcpStream::connect(self.address).await.expect("it listens");
        let name = ServerName::try_from(NAME).expect("a name");
        self.connector
            .connect(name, connection)
            .await
            .expect("it is the console")
    }

    /// Everything that comes until the connection ends.
    pub async fn says(&self, request: &str) -> String {
        let mut connection = self.connect().await;
        connection.write_all(request.as_bytes()).await.expect("sent");
        rest(&mut connection).await
    }
}

pub async fn rest(connection: &mut TlsStream<TcpStream>) -> String {
    let mut all = Vec::new();
    // One that is cut says no goodbye of TLS.
    let _cut = timeout(LONG, connection.read_to_end(&mut all))
        .await
        .expect("the connection ends");
    String::from_utf8_lossy(&all).into_owned()
}

pub fn cookies(browser: &Browser) -> String {
    let all: Vec<String> = browser
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    all.join("; ")
}

pub fn run(test: impl Future<Output = ()>) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    runtime.expect("a runtime").block_on(test);
}

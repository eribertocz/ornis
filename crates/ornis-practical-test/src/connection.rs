//! The program's connection to the candidate it started on this computer (PRT-3.2): HTTPS to
//! `<installation>-id.local:8443`, trusting only the root of the local authority. The program
//! reaches the candidate on the loopback address, so that it needs no resolution of the name.

use crate::http::{Answer, Request, exchange};
use ornis_authority::Certificate;
use rustls::{ClientConfig, RootCertStore};
use rustls_pki_types::CertificateDer;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::runtime::Handle;

/// The port of the candidate (NET-4.2, the bundled provider's row after the test client's 443).
pub const CANDIDATE_PORT: u16 = 8443;

/// A connection to the candidate.
pub trait CandidateApi {
    /// Send `request` to the candidate and give its answer.
    fn send(&self, request: &Request) -> io::Result<Answer>;
}

/// The client configuration that trusts only `root`.
pub fn trusting_root(root: &Certificate) -> io::Result<Arc<ClientConfig>> {
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(root.der().to_vec()))
        .map_err(io::Error::other)?;
    let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// The candidate on this computer.
#[derive(Clone)]
pub struct LocalCandidate {
    runtime: Handle,
    config: Arc<ClientConfig>,
    address: SocketAddr,
    host: String,
}

impl LocalCandidate {
    /// The candidate serving `host` on the loopback address and `port`, trusted through `root`.
    pub fn new(runtime: Handle, root: &Certificate, host: String, port: u16) -> io::Result<Self> {
        Ok(Self {
            runtime,
            config: trusting_root(root)?,
            address: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            host,
        })
    }
}

impl LocalCandidate {
    /// Send `request` to the candidate, from a task of the runtime.
    pub async fn send_async(&self, request: &Request) -> io::Result<Answer> {
        exchange(Arc::clone(&self.config), self.address, &self.host, request).await
    }

    /// The origin of the candidate, `https://<host>:<port>`, as its addresses start.
    pub fn origin(&self) -> String {
        format!("https://{}:{}", self.host, self.address.port())
    }
}

impl CandidateApi for LocalCandidate {
    fn send(&self, request: &Request) -> io::Result<Answer> {
        self.runtime.block_on(self.send_async(request))
    }
}

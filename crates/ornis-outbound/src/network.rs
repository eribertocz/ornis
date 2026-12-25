//! The network behind the door: that of the system, private to this crate, and one for tests.

use rustls::pki_types::CertificateDer;
use rustls::{ClientConfig, RootCertStore};
use rustls_platform_verifier::BuilderVerifierExt;
use std::collections::{BTreeMap, VecDeque};
use std::io::{Error, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, DuplexStream};
use tokio::net::TcpStream;

/// An open connection: bytes both ways.
pub trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

/// A connection being opened.
pub type Connecting<'a> = Pin<Box<dyn Future<Output = std::io::Result<Box<dyn Stream>>> + Send + 'a>>;

/// A name being resolved.
pub type Resolving<'a> = Pin<Box<dyn Future<Output = std::io::Result<Vec<SocketAddr>>> + Send + 'a>>;

/// Resolves names and opens connections, whoever they go to: [`Outbound`](crate::Outbound) alone uses it, after the
/// list allowed one.
pub trait Network: Send + Sync {
    /// Every address of the host `name`, at least one, each with `port`.
    fn resolve<'a>(&'a self, name: &'a str, port: u16) -> Resolving<'a>;

    /// Open a connection to `address`.
    fn connect(&self, address: SocketAddr) -> Connecting<'_>;
}

/// The network of the computer. It is not public: no other crate can use it.
pub(crate) struct SystemNetwork;

impl Network for SystemNetwork {
    fn resolve<'a>(&'a self, name: &'a str, port: u16) -> Resolving<'a> {
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((name, port)).await?.collect();
            if addresses.is_empty() {
                return Err(Error::from(ErrorKind::NotFound));
            }
            Ok(addresses)
        })
    }

    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        Box::pin(async move {
            let stream = TcpStream::connect(address).await?;
            stream.set_nodelay(true)?;
            Ok(Box::new(stream) as Box<dyn Stream>)
        })
    }
}

/// The TLS of the door towards the proxy: the public roots of the system.
pub fn system_tls() -> Result<Arc<ClientConfig>, rustls::Error> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions()?;
    Ok(Arc::new(builder.with_platform_verifier()?.with_no_client_auth()))
}

/// The TLS that trusts only these roots, each a certificate in DER: that of the local authority (NET-2.3).
pub fn tls_of_roots(roots: &[Vec<u8>]) -> Result<Arc<ClientConfig>, rustls::Error> {
    let mut store = RootCertStore::empty();
    for root in roots {
        store.add(CertificateDer::from(root.clone()))?;
    }
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions()?;
    Ok(Arc::new(builder.with_root_certificates(store).with_no_client_auth()))
}

/// What a simulated network does with a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkFault {
    /// The other end refuses it.
    Refuse,
    /// It opens after this time.
    Delay(Duration),
}

#[derive(Default)]
struct Simulated {
    faults: VecDeque<Option<NetworkFault>>,
    names: BTreeMap<String, VecDeque<Vec<IpAddr>>>,
    resolved: Vec<String>,
    opened: Vec<(SocketAddr, DuplexStream)>,
}

/// The address of every name of a simulated network that a test gave none.
pub const SIMULATED_ADDRESS: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));

/// A network in memory, for tests: it keeps the other end of each connection. Its copies are the
/// same network.
#[derive(Clone, Default)]
pub struct SimulatedNetwork {
    state: Arc<Mutex<Simulated>>,
}

impl SimulatedNetwork {
    /// Make the next connections meet these faults, one each; `None` is a connection that works.
    pub fn faults(&self, faults: impl IntoIterator<Item = Option<NetworkFault>>) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.faults.extend(faults);
    }

    /// Give `name` these addresses, one answer after the other; the last one stays.
    pub fn answers(&self, name: &str, answers: impl IntoIterator<Item = Vec<IpAddr>>) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.names.insert(name.to_owned(), answers.into_iter().collect());
    }

    /// The names resolved since the last call, in order.
    pub fn resolved(&self) -> Vec<String> {
        std::mem::take(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner).resolved)
    }

    /// The connections opened since the last call, each with its address and its other end.
    pub fn opened(&self) -> Vec<(SocketAddr, DuplexStream)> {
        std::mem::take(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner).opened)
    }
}

impl Network for SimulatedNetwork {
    fn resolve<'a>(&'a self, name: &'a str, port: u16) -> Resolving<'a> {
        Box::pin(async move {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.resolved.push(name.to_owned());
            let addresses = match state.names.get_mut(name) {
                Some(answers) if answers.len() > 1 => answers.pop_front(),
                Some(answers) => answers.front().cloned(),
                None => Some(vec![SIMULATED_ADDRESS]),
            };
            let addresses = addresses.filter(|addresses| !addresses.is_empty());
            let addresses = addresses.ok_or(Error::from(ErrorKind::NotFound))?;
            Ok(addresses
                .into_iter()
                .map(|address| SocketAddr::new(address, port))
                .collect())
        })
    }

    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        Box::pin(async move {
            let fault = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                state.faults.pop_front().flatten()
            };
            match fault {
                Some(NetworkFault::Refuse) => return Err(Error::from(ErrorKind::ConnectionRefused)),
                Some(NetworkFault::Delay(time)) => tokio::time::sleep(time).await,
                None => {}
            }
            let (near, far) = tokio::io::duplex(1 << 16);
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.opened.push((address, far));
            Ok(Box::new(near) as Box<dyn Stream>)
        })
    }
}

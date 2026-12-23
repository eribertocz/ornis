//! The network behind the door: that of the system, private to this crate, and one for tests.

use crate::list::Endpoint;
use ornis_configuration::Host;
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;
use std::collections::VecDeque;
use std::io::{Error, ErrorKind};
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

/// Opens connections, whoever they go to: [`Outbound`](crate::Outbound) alone uses it, after the
/// list allowed one.
pub trait Network: Send + Sync {
    /// Open a connection to `endpoint`.
    fn connect<'a>(&'a self, endpoint: &'a Endpoint) -> Connecting<'a>;
}

/// The network of the computer. It is not public: outside this crate nothing opens a connection.
pub(crate) struct SystemNetwork;

impl Network for SystemNetwork {
    fn connect<'a>(&'a self, endpoint: &'a Endpoint) -> Connecting<'a> {
        Box::pin(async move {
            let stream = match &endpoint.host {
                Host::Name(name) => TcpStream::connect((name.as_str(), endpoint.port)).await?,
                Host::Address(address) => TcpStream::connect((*address, endpoint.port)).await?,
            };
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
    opened: Vec<(Endpoint, DuplexStream)>,
}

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

    /// The connections opened since the last call, each with its other end.
    pub fn opened(&self) -> Vec<(Endpoint, DuplexStream)> {
        std::mem::take(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner).opened)
    }
}

impl Network for SimulatedNetwork {
    fn connect<'a>(&'a self, endpoint: &'a Endpoint) -> Connecting<'a> {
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
            state.opened.push((endpoint.clone(), far));
            Ok(Box::new(near) as Box<dyn Stream>)
        })
    }
}

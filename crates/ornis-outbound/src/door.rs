//! The door: the list first, then the address, then the network, through the proxy when there is
//! one.

use crate::list::{Endpoint, List, Request};
use crate::network::{Network, Stream, SystemNetwork};
use crate::proxy::connect_through;
use ornis_clock::{Monotonic, SystemMonotonic};
use ornis_configuration::{Configuration, Host};
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use std::fmt;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio_rustls::TlsConnector;

/// The longest time to open a connection, the proxy included.
const LONGEST_OPENING: Duration = Duration::from_secs(30);

/// Why a connection was not opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutboundError {
    /// The list of CFG-3 does not allow it: nothing left the computer.
    NotAllowed,
    /// The host has an address that the caller refuses (CFG-3.5): no connection was opened.
    AddressRefused,
    /// The other end, or the proxy, could not be reached or refused.
    Failed(ErrorKind),
}

impl fmt::Display for OutboundError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAllowed => formatter.write_str("the list of outbound connections does not allow it"),
            Self::AddressRefused => formatter.write_str("the host has an address that is refused"),
            Self::Failed(kind) => write!(formatter, "the connection failed: {kind}"),
        }
    }
}

impl std::error::Error for OutboundError {}

impl From<std::io::Error> for OutboundError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.kind())
    }
}

/// A connection being opened by the door.
pub type Opening<'a> = Pin<Box<dyn Future<Output = Result<Box<dyn Stream>, OutboundError>> + Send + 'a>>;

/// A condition for every address of a host, such as that of the provider (IDP-2.1). An IPv4 address
/// written as an IPv6 one is given as what it is.
pub type AddressCondition<'a> = &'a (dyn Fn(IpAddr) -> bool + Sync);

/// The door of the outbound connections. It sends nothing of its own but the request to the
/// proxy (CFG-3.3).
pub struct Outbound {
    list: List,
    proxy: Option<Endpoint>,
    tls: TlsConnector,
    network: Box<dyn Network>,
    clock: Arc<dyn Monotonic + Send + Sync>,
}

impl Outbound {
    /// The door of this computer, with the `list` of its configuration. `tls` is what the proxy
    /// must prove, [`system_tls`](crate::system_tls) in a program.
    pub fn new(configuration: &Configuration, list: List, tls: Arc<ClientConfig>) -> Self {
        let clock = Arc::new(SystemMonotonic::new());
        Self::over(configuration, list, tls, Box::new(SystemNetwork), clock)
    }

    /// The same door over another `network` and another `clock`, for tests.
    pub fn over(
        configuration: &Configuration,
        list: List,
        tls: Arc<ClientConfig>,
        network: Box<dyn Network>,
        clock: Arc<dyn Monotonic + Send + Sync>,
    ) -> Self {
        Self {
            list,
            proxy: configuration.network.proxy.as_ref().map(Endpoint::of),
            tls: TlsConnector::from(tls),
            network,
            clock,
        }
    }

    /// Open the connection that `request` asks, if the list allows it now.
    pub fn open<'a>(&'a self, request: &'a Request) -> Opening<'a> {
        self.open_with(request, None)
    }

    /// The same, only if every address of the host meets `condition` (CFG-3.5). The connection
    /// goes to an address that was checked: the name is not resolved again.
    pub fn open_if<'a>(&'a self, request: &'a Request, condition: AddressCondition<'a>) -> Opening<'a> {
        self.open_with(request, Some(condition))
    }

    fn open_with<'a>(&'a self, request: &'a Request, condition: Option<AddressCondition<'a>>) -> Opening<'a> {
        Box::pin(async move {
            if !self.list.allows(request) {
                return Err(OutboundError::NotAllowed);
            }
            let end = self.clock.elapsed() + LONGEST_OPENING;
            let opening = tokio::time::timeout(LONGEST_OPENING, self.reach(&request.endpoint, condition, end));
            opening.await.map_err(|_| OutboundError::Failed(ErrorKind::TimedOut))?
        })
    }

    /// Through the proxy when there is one, whatever the port; directly to a host that is written
    /// as a loopback one (CFG-3.6, CFG-3.7), because a proxy would reach its own. What a name
    /// resolves to never decides it. `end` is the moment of the clock when the time ends.
    async fn reach(
        &self,
        endpoint: &Endpoint,
        condition: Option<AddressCondition<'_>>,
        end: Duration,
    ) -> Result<Box<dyn Stream>, OutboundError> {
        let Some(proxy) = &self.proxy else {
            let addresses = self.addresses(endpoint, condition).await?;
            return Ok(self.connect(&addresses, end).await?);
        };
        let loopback = is_loopback(&endpoint.host);
        // Only the proxy resolves a name without a condition: this computer may be unable to.
        if loopback || condition.is_some() {
            let addresses = self.addresses(endpoint, condition).await?;
            if loopback {
                return Ok(self.connect(&addresses, end).await?);
            }
        }
        self.through(proxy, endpoint, end).await
    }

    /// Every address of `endpoint`, its name resolved once, if all of them meet `condition`. The
    /// names of this computer are never asked to a server (CFG-3.7).
    async fn addresses(
        &self,
        endpoint: &Endpoint,
        condition: Option<AddressCondition<'_>>,
    ) -> Result<Vec<SocketAddr>, OutboundError> {
        let addresses = match &endpoint.host {
            Host::Name(_) if is_loopback(&endpoint.host) => {
                LOOPBACK.map(|address| SocketAddr::new(address, endpoint.port)).into()
            }
            Host::Name(name) => self.network.resolve(name, endpoint.port).await?,
            Host::Address(address) => vec![SocketAddr::new(*address, endpoint.port)],
        };
        let refused = |address: &SocketAddr| condition.is_some_and(|meets| !meets(address.ip().to_canonical()));
        if addresses.iter().any(refused) {
            return Err(OutboundError::AddressRefused);
        }
        Ok(addresses)
    }

    /// A connection to the first of `addresses` that answers. Each has an equal part of the time
    /// that is left until `end`, so that one that never answers does not stop the next, and what
    /// one did not use is for those after it.
    async fn connect(&self, addresses: &[SocketAddr], end: Duration) -> std::io::Result<Box<dyn Stream>> {
        let mut last = ErrorKind::NotFound.into();
        for (address, addresses_left) in addresses.iter().zip((1..=addresses.len()).rev()) {
            let time_left = end.saturating_sub(self.clock.elapsed());
            let part = time_left / u32::try_from(addresses_left).unwrap_or(u32::MAX);
            match tokio::time::timeout(part, self.network.connect(*address)).await {
                Ok(Ok(stream)) => return Ok(stream),
                Ok(Err(error)) => last = error,
                Err(_) => last = ErrorKind::TimedOut.into(),
            }
        }
        Err(last)
    }

    async fn through(
        &self,
        proxy: &Endpoint,
        endpoint: &Endpoint,
        end: Duration,
    ) -> Result<Box<dyn Stream>, OutboundError> {
        let name = match &proxy.host {
            Host::Name(name) => {
                ServerName::try_from(name.clone()).map_err(|_| OutboundError::Failed(ErrorKind::InvalidInput))?
            }
            Host::Address(address) => ServerName::from(*address),
        };
        let stream = self.connect(&self.addresses(proxy, None).await?, end).await?;
        let mut stream = self.tls.connect(name, stream).await?;
        connect_through(&mut stream, endpoint).await?;
        Ok(Box::new(stream))
    }
}

/// The addresses of a name that is kept for this computer (RFC 6761).
const LOOPBACK: [IpAddr; 2] = [IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)];

/// Whether `host` is written as this computer alone (CFG-3.7): an address of `127.0.0.0/8`, also in
/// its IPv6 form, `::1`, or a name that is kept for it.
fn is_loopback(host: &Host) -> bool {
    match host {
        Host::Address(address) => address.to_canonical().is_loopback(),
        Host::Name(name) => name == "localhost" || name.ends_with(".localhost"),
    }
}

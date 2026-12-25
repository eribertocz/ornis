//! One HTTP/1.1 exchange over TLS: the connection of this program, and the exchange of
//! `ornis-outbound` over it.

pub use ornis_outbound::http::{Answer, Request, Whole, collect};
use rustls::ClientConfig;
use rustls_pki_types::ServerName;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

/// The longest wait of one exchange.
pub const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(120);

/// Send `request` to `address` over TLS, for the server `host`, which is also the `Host` header.
pub async fn exchange(
    config: Arc<ClientConfig>,
    address: SocketAddr,
    host: &str,
    request: &Request,
) -> io::Result<Answer> {
    tokio::time::timeout(EXCHANGE_TIMEOUT, exchange_now(config, address, host, request))
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
}

/// [`exchange`], with no limit of time.
async fn exchange_now(
    config: Arc<ClientConfig>,
    address: SocketAddr,
    host: &str,
    request: &Request,
) -> io::Result<Answer> {
    let name = ServerName::try_from(host.to_owned()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let tcp = TcpStream::connect(address).await?;
    let tls = TlsConnector::from(config).connect(name, tcp).await?;
    ornis_outbound::http::exchange(tls, host, request).await
}

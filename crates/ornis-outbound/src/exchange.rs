//! One request over HTTPS through the door, with a limit for everything that the other end decides: how
//! long it takes, how long its answer is and how many headers it has.

use crate::door::{AddressCondition, Outbound, OutboundError};
use crate::http::{self, exchange_at_most};
use crate::list::{Destination, Endpoint, Request};
use crate::network::Stream;
use ornis_configuration::Host;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use std::fmt;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::Duration;
use tokio_rustls::TlsConnector;

/// The port of HTTPS, and that of HTTP.
const HTTPS: u16 = 443;
const HTTP: u16 = 80;

/// What the other end may take and send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The longest time of the whole exchange, the connection included.
    pub time: Duration,
    /// The most bytes of the body of the answer.
    pub body: usize,
}

/// Why there is no answer. It says nothing of what the other end did with the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExchangeError {
    /// The connection was not opened.
    Outbound(OutboundError),
    /// The answer did not end in time.
    TimedOut,
    /// The body of the answer is longer than its limit.
    TooLarge,
    /// The other end did not prove its name, ended the connection or did not speak HTTP.
    Broken,
}

impl fmt::Display for ExchangeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outbound(error) => error.fmt(formatter),
            Self::TimedOut => formatter.write_str("the answer did not end in time"),
            Self::TooLarge => formatter.write_str("the answer is too long"),
            Self::Broken => formatter.write_str("the connection gave no answer"),
        }
    }
}

impl std::error::Error for ExchangeError {}

impl From<OutboundError> for ExchangeError {
    fn from(error: OutboundError) -> Self {
        Self::Outbound(error)
    }
}

impl From<std::io::Error> for ExchangeError {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            ErrorKind::FileTooLarge => Self::TooLarge,
            _ => Self::Broken,
        }
    }
}

/// `stream` inside TLS, once the other end proved with `tls` that it is `host`.
pub async fn secure(
    stream: Box<dyn Stream>,
    host: &Host,
    tls: &Arc<ClientConfig>,
) -> Result<Box<dyn Stream>, ExchangeError> {
    let name = match host {
        Host::Name(name) => ServerName::try_from(name.clone()).map_err(|_| ExchangeError::Broken)?,
        Host::Address(address) => ServerName::from(*address),
    };
    let secured = TlsConnector::from(Arc::clone(tls)).connect(name, stream).await?;
    Ok(Box::new(secured))
}

/// One exchange that is asked for.
#[derive(Clone, Copy)]
pub struct Exchange<'a> {
    /// The connection, as the list has to allow it.
    pub to: &'a Request,
    /// What every address of its host has to meet (CFG-3.5).
    pub condition: Option<AddressCondition<'a>>,
    /// The server that the other end must prove to be, when it is not the host of the connection: a
    /// service of this computer is reached on the loopback, with its own name.
    pub server: Option<&'a Endpoint>,
    /// How it proves it.
    pub tls: &'a Arc<ClientConfig>,
    /// What it may take and send.
    pub limits: Limits,
}

impl Outbound {
    /// Send `sent` over HTTPS as `asked` says, if the list allows it now. No redirect is followed.
    pub async fn exchange(&self, asked: Exchange<'_>, sent: &http::Request) -> Result<http::Answer, ExchangeError> {
        let server = asked.server.unwrap_or(&asked.to.endpoint);
        let exchanging = async {
            let stream = match asked.condition {
                Some(condition) => self.open_if(asked.to, condition).await?,
                None => self.open(asked.to).await?,
            };
            let stream = secure(stream, &server.host, asked.tls).await?;
            Ok(exchange_at_most(stream, &host_header(server, HTTPS), sent, asked.limits.body).await?)
        };
        let answered = tokio::time::timeout(asked.limits.time, exchanging).await;
        answered.unwrap_or(Err(ExchangeError::TimedOut))
    }

    /// The same over HTTP, without TLS, only for the time stamps of row 6: what is sent is a digest and what comes back is
    /// signed (BKP-4.7).
    pub async fn exchange_signed(
        &self,
        to: &Request,
        sent: &http::Request,
        limits: Limits,
    ) -> Result<http::Answer, ExchangeError> {
        if to.destination != Destination::TimeStamps {
            return Err(OutboundError::NotAllowed.into());
        }
        let exchanging = async {
            let stream = self.open(to).await?;
            Ok(exchange_at_most(stream, &host_header(&to.endpoint, HTTP), sent, limits.body).await?)
        };
        let answered = tokio::time::timeout(limits.time, exchanging).await;
        answered.unwrap_or(Err(ExchangeError::TimedOut))
    }
}

/// The `Host` header of a server: its port only when it is not `usual`, that of its scheme.
fn host_header(endpoint: &Endpoint, usual: u16) -> String {
    match endpoint.port {
        port if port == usual => endpoint.host.to_string(),
        _ => endpoint.to_string(),
    }
}

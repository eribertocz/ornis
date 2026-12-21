//! One HTTP/1.1 exchange over TLS, with hyper and rustls (TEC-1): the request, its answer, and
//! the bodies of both held in memory.

use hyper::body::{Body, Bytes, Frame, Incoming};
use hyper_util::rt::TokioIo;
use rustls::ClientConfig;
use rustls_pki_types::ServerName;
use std::convert::Infallible;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

/// The longest wait of one exchange.
pub const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(120);

/// A body held whole in memory.
#[derive(Clone, Debug, Default)]
pub struct Whole(Option<Bytes>);

impl Whole {
    /// The body `bytes`.
    pub fn new(bytes: impl Into<Bytes>) -> Self {
        let bytes = bytes.into();
        Self((!bytes.is_empty()).then_some(bytes))
    }
}

impl Body for Whole {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(self.0.take().map(|bytes| Ok(Frame::data(bytes))))
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_none()
    }

    fn size_hint(&self) -> hyper::body::SizeHint {
        let length = self.0.as_ref().map_or(0, Bytes::len);
        hyper::body::SizeHint::with_exact(u64::try_from(length).unwrap_or(u64::MAX))
    }
}

/// A request to send.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// The method, such as `GET`.
    pub method: String,
    /// The path and the query, such as `/api/admin/users?search=admin`.
    pub target: String,
    /// The headers, the `Host` header left out.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Request {
    /// A `GET` of `target`.
    pub fn get(target: impl Into<String>) -> Self {
        Self {
            method: "GET".to_owned(),
            target: target.into(),
            ..Self::default()
        }
    }

    /// The same request with the header `name: value`.
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

/// The answer to a request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// The status code.
    pub status: u16,
    /// The `Location` header, if any.
    pub location: Option<String>,
    /// The body.
    pub body: Vec<u8>,
}

/// The whole of an incoming body.
pub async fn collect(mut body: Incoming) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(frame) = std::future::poll_fn(|context| Pin::new(&mut body).poll_frame(context)).await {
        let frame = frame.map_err(io::Error::other)?;
        if let Ok(data) = frame.into_data() {
            bytes.extend_from_slice(&data);
        }
    }
    Ok(bytes)
}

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
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(tls))
        .await
        .map_err(io::Error::other)?;
    let _connection = tokio::spawn(connection);
    let mut builder = hyper::Request::builder()
        .method(request.method.as_str())
        .uri(request.target.as_str())
        .header("host", host);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    let built = builder
        .body(Whole::new(request.body.clone()))
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let response = sender.send_request(built).await.map_err(io::Error::other)?;
    let status = response.status().as_u16();
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = collect(response.into_body()).await?;
    Ok(Answer { status, location, body })
}

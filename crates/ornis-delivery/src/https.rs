//! The HTTPS transport of `check --release`: hyper with rustls, the public roots of the system
//! through `rustls-platform-verifier` (TEC-1), HTTP/1.1 only, no proxy (DLV-14.15), no redirect
//! followed, and a request only to a host of [`crate::transport::ALLOWED_HOSTS`].

use crate::transport::{Answer, Transport, TransportError, is_allowed};
use hyper::body::{Body, Bytes, Frame, Incoming};
use hyper::header::{ACCEPT, LOCATION, USER_AGENT};
use hyper::{Request, Response};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use std::convert::Infallible;
use std::io::Write;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::runtime::Runtime;

/// The user agent of every request (DLV-14.15): the program and the version of `ornis`,
/// nothing of the machine.
pub const AGENT: &str = concat!("ornis-delivery/", env!("CARGO_PKG_VERSION"));

/// The media type the GitHub REST API answers in.
const GITHUB_JSON: &str = "application/vnd.github+json";

/// The empty body of a GET request.
#[derive(Clone, Copy, Debug, Default)]
struct NoBody;

impl Body for NoBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(None)
    }

    fn is_end_stream(&self) -> bool {
        true
    }
}

/// The HTTPS client of `check --release`.
pub struct Https {
    runtime: Runtime,
    client: Client<HttpsConnector<HttpConnector>, NoBody>,
}

impl Https {
    /// A client that trusts the public roots of the system, or `None` when they cannot be
    /// loaded or the runtime cannot start.
    pub fn new() -> Option<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .ok()?;
        let connector = HttpsConnectorBuilder::new()
            .with_provider_and_platform_verifier(rustls::crypto::aws_lc_rs::default_provider())
            .ok()?
            .https_only()
            .enable_http1()
            .build();
        let client = Client::builder(TokioExecutor::new()).build(connector);
        Some(Self { runtime, client })
    }

    /// Sends the request and writes the body of a `200` answer.
    async fn fetch(&self, url: &str, body: &mut dyn Write) -> Result<Answer, TransportError> {
        let request = Request::get(url)
            .header(USER_AGENT, AGENT)
            .header(ACCEPT, GITHUB_JSON)
            .body(NoBody)
            .map_err(|_| TransportError::NotAllowed)?;
        let response = self.client.request(request).await.map_err(|_| TransportError::Failed)?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get(LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        if status == 200 {
            write_body(response, body).await?;
        }
        Ok(Answer { status, location })
    }
}

/// Writes every data frame of the body of a response.
async fn write_body(response: Response<Incoming>, sink: &mut dyn Write) -> Result<(), TransportError> {
    let mut body = response.into_body();
    while let Some(frame) = std::future::poll_fn(|context| Pin::new(&mut body).poll_frame(context)).await {
        let frame = frame.map_err(|_| TransportError::Failed)?;
        if let Ok(data) = frame.into_data() {
            sink.write_all(&data).map_err(|_| TransportError::Failed)?;
        }
    }
    Ok(())
}

impl Transport for Https {
    fn get(&self, url: &str, body: &mut dyn Write) -> Result<Answer, TransportError> {
        if !is_allowed(url) {
            return Err(TransportError::NotAllowed);
        }
        self.runtime.block_on(self.fetch(url, body))
    }
}

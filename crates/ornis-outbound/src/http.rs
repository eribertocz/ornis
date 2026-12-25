//! One HTTP/1.1 exchange over a connection that is already open, with hyper (TEC-1): the request, its
//! answer, and the bodies of both held in memory.

use hyper::body::{Body, Bytes, Frame, Incoming};
use hyper_util::rt::TokioIo;
use std::convert::Infallible;
use std::fmt;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite};

/// A body held whole in memory.
#[derive(Clone, Default)]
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
#[derive(Clone, Default, PartialEq, Eq)]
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

impl fmt::Debug for Request {
    /// Without its query, its headers and its body: they may hold a code, a token or a key (ENG-1.15).
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.target.split('?').next().unwrap_or_default();
        write!(formatter, "Request({} {path})", self.method)
    }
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
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The status code.
    pub status: u16,
    /// The headers, their names in lower case. One whose value is not text is left out.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl fmt::Debug for Answer {
    /// Without its headers and its body, which may hold a cookie or a token.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Answer({}, {} bytes)", self.status, self.body.len())
    }
}

impl Answer {
    /// The value of the first header `name`, written in lower case.
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(known, _)| known == name);
        found.map(|(_, value)| value.as_str())
    }
}

/// The whole of an incoming body.
pub async fn collect(body: Incoming) -> io::Result<Vec<u8>> {
    collect_at_most(body, usize::MAX).await
}

/// The whole of an incoming body of at most `limit` bytes: what is more is never read.
async fn collect_at_most(mut body: Incoming, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(frame) = std::future::poll_fn(|context| Pin::new(&mut body).poll_frame(context)).await {
        let frame = frame.map_err(io::Error::other)?;
        if let Ok(data) = frame.into_data() {
            if data.len() > limit - bytes.len() {
                return Err(io::Error::from(io::ErrorKind::FileTooLarge));
            }
            bytes.extend_from_slice(&data);
        }
    }
    Ok(bytes)
}

/// Send `request` over `stream` to the server `host`, which is the `Host` header.
pub async fn exchange<S>(stream: S, host: &str, request: &Request) -> io::Result<Answer>
where
    S: AsyncRead + AsyncWrite + Send + Unpin + 'static,
{
    exchange_at_most(stream, host, request, usize::MAX).await
}

/// [`exchange`], with an answer whose body has at most `limit` bytes, and whose head has at most
/// [`MOST_HEADERS`] headers in [`LONGEST_HEAD`] bytes.
pub(crate) async fn exchange_at_most<S>(stream: S, host: &str, request: &Request, limit: usize) -> io::Result<Answer>
where
    S: AsyncRead + AsyncWrite + Send + Unpin + 'static,
{
    let mut builder = hyper::client::conn::http1::Builder::new();
    builder.max_headers(MOST_HEADERS).max_buf_size(LONGEST_HEAD);
    let handshake = builder.handshake(TokioIo::new(stream));
    let (mut sender, connection) = handshake.await.map_err(io::Error::other)?;
    // The connection ends with this call, whatever the other end does.
    let connection = Ending(tokio::spawn(connection));
    let mut builder = hyper::Request::builder()
        .method(request.method.as_str())
        .uri(request.target.as_str())
        .header("host", host);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    let built = builder.body(Whole::new(request.body.clone()));
    let built = built.map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let response = sender.send_request(built).await.map_err(io::Error::other)?;
    let status = response.status().as_u16();
    let headers = response.headers().iter();
    let headers = headers.filter_map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned())));
    let headers = headers.collect();
    let body = collect_at_most(response.into_body(), limit).await?;
    drop(connection);
    Ok(Answer { status, headers, body })
}

/// The most headers of an answer.
const MOST_HEADERS: usize = 100;
/// The most bytes of the head of an answer.
const LONGEST_HEAD: usize = 64 * 1024;

/// The task of a connection, ended when it is dropped.
struct Ending<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for Ending<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

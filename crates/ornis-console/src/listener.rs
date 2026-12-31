//! The connections of the console: TLS 1.2 or later and HTTP/1.1, each with a limit of size and of time, and so many at a time
//! as this computer can serve. Whoever waits or says too much loses its own, and the console goes on for the others.

use crate::answer::{Answer, Content};
use crate::asked::{Asked, LONGEST_BODY};
use crate::body::Sent;
use crate::console::Console;
use crate::patient::Patient;
use crate::program::Program;
use crate::stream::events;
use http::{HeaderName, HeaderValue, Request, Response, StatusCode};
use hyper::body::{Body, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use rustls::ServerConfig;
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::sync::watch::Receiver;
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;

/// What a connection may take.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The most connections at a time.
    pub connections: usize,
    /// The most of one address of the network.
    pub of_one_address: usize,
    /// How long the greeting of TLS, the head of a request, its body, and each write may take, each of them. A connection
    /// without a request ends after the same time.
    pub patience: Duration,
}

impl Limits {
    /// Those of the console.
    pub const CONSOLE: Self = Self {
        connections: 256,
        of_one_address: 48,
        patience: Duration::from_secs(10),
    };
}

/// The most bytes of the head of a request.
const LONGEST_HEAD: usize = 16 * 1024;
/// The most headers of one.
const MOST_HEADERS: usize = 64;
/// How long after an error of the system the next connection is asked for.
const AGAIN: Duration = Duration::from_millis(100);

/// The connections of each address now.
type Counted = Arc<Mutex<HashMap<IpAddr, usize>>>;

/// One connection of an address, for as long as it lives.
struct Place(Counted, IpAddr);

impl Place {
    fn of(counted: &Counted, address: IpAddr, most: usize) -> Option<Self> {
        let mut known = counted.lock().unwrap_or_else(PoisonError::into_inner);
        let count = known.entry(address).or_default();
        let is_free = *count < most;
        *count += usize::from(is_free);
        is_free.then(|| Self(counted.clone(), address))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = known.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                known.remove(&self.1);
            }
        }
    }
}

/// Serve `console` at `listener`, with the certificate that `tls` has at each moment, until nobody listens for its end any
/// more. It never ends by itself.
pub async fn serve<P: Program>(
    console: Arc<Console<P>>,
    listener: TcpListener,
    tls: Receiver<Arc<ServerConfig>>,
    limits: Limits,
) {
    let (all, counted) = (Arc::new(Semaphore::new(limits.connections)), Counted::default());
    loop {
        let Ok((connection, from)) = listener.accept().await else {
            tokio::time::sleep(AGAIN).await;
            continue;
        };
        let address = from.ip().to_canonical();
        let place = all.clone().try_acquire_owned().ok();
        let Some(place) = place.zip(Place::of(&counted, address, limits.of_one_address)) else {
            continue;
        };
        // A small answer never waits for the next one.
        let _is_quick = connection.set_nodelay(true);
        let greeting = TlsAcceptor::from(tls.borrow().clone()).accept(Patient::new(connection, limits.patience));
        let console = console.clone();
        let _serving = tokio::spawn(async move {
            let _place = place;
            if let Ok(Ok(connection)) = timeout(limits.patience, greeting).await {
                converse(console, connection, address, limits.patience).await;
            }
        });
    }
}

/// Answer every request of `connection`.
async fn converse<P: Program>(
    console: Arc<Console<P>>,
    connection: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    from: IpAddr,
    patience: Duration,
) {
    let service = service_fn(move |request| {
        let console = console.clone();
        async move { Ok::<_, Infallible>(respond(console, request, from, patience).await) }
    });
    let mut protocol = http1::Builder::new();
    protocol
        .timer(TokioTimer::new())
        .header_read_timeout(patience)
        .max_buf_size(LONGEST_HEAD)
        .max_headers(MOST_HEADERS);
    // What went wrong in a connection is of whoever opened it.
    let _ended = protocol.serve_connection(TokioIo::new(connection), service).await;
}

async fn respond<P: Program>(
    console: Arc<Console<P>>,
    request: Request<Incoming>,
    from: IpAddr,
    patience: Duration,
) -> Response<Sent> {
    let is_head = request.method() == http::Method::HEAD;
    let asked = match timeout(patience, read(request, from)).await {
        Ok(Ok(asked)) => asked,
        // The rest of the body is not read, so the connection cannot go on.
        Ok(Err(status)) => return sent(&console, Answer::empty(status).with("connection", "close"), is_head),
        Err(_) => return sent(&console, Answer::empty(408).with("connection", "close"), is_head),
    };
    let own = console.clone();
    let answer = tokio::task::spawn_blocking(move || own.answer(&asked)).await;
    sent(&console, answer.unwrap_or_else(|_| Answer::empty(500)), is_head)
}

/// The request as the console reads it; the status that refuses it when it is too long or is not one.
async fn read(request: Request<Incoming>, from: IpAddr) -> Result<Asked, u16> {
    let (head, mut body) = request.into_parts();
    // The console is no proxy: the form of the address with a host in it is of nobody who uses it.
    if head.uri.authority().is_some() || body.size_hint().lower() > LONGEST_BODY as u64 {
        return Err(if head.uri.authority().is_some() { 400 } else { 413 });
    }
    let mut asked = Asked {
        method: head.method.as_str().to_owned(),
        path: head.uri.path().to_owned(),
        query: head.uri.query().unwrap_or_default().to_owned(),
        from: Some(from),
        ..Asked::default()
    };
    for (name, value) in &head.headers {
        let value = value.to_str().map_err(|_| 400_u16)?;
        asked.headers.push((name.as_str().to_owned(), value.to_owned()));
    }
    while let Some(frame) = std::future::poll_fn(|context| Pin::new(&mut body).poll_frame(context)).await {
        let Ok(piece) = frame.map_err(|_| 400_u16)?.into_data() else {
            continue;
        };
        if asked.body.len() + piece.len() > LONGEST_BODY {
            return Err(413);
        }
        asked.body.extend_from_slice(&piece);
    }
    Ok(asked)
}

/// `answer` with the headers of every answer (NET-4.6).
fn sent<P: Program>(console: &Arc<Console<P>>, answer: Answer, is_head: bool) -> Response<Sent> {
    let body = match answer.content {
        Content::Whole(_) if is_head => Sent::Whole(None),
        Content::Whole(bytes) => Sent::Whole(Some(bytes)),
        Content::Events { task, session } => Sent::Events(events(console.clone(), task, session)),
    };
    let mut response = Response::new(body);
    *response.status_mut() = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let every = console
        .headers()
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()));
    let own = answer.headers.iter().map(|(name, value)| (*name, value.as_str()));
    for (name, value) in every.chain(own) {
        // An address of the provider that is no text of a header is not sent.
        if let (Ok(name), Ok(value)) = (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(value)) {
            response.headers_mut().append(name, value);
        }
    }
    response
}

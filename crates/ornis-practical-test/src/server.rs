//! The servers of the test client and the root pages: HTTP/1.1 with hyper, over TLS or plain.

use crate::http::Whole;
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// The answer of a handler.
pub type Response = hyper::Response<Whole>;
/// The future of an answer.
pub type Answering = Pin<Box<dyn Future<Output = Response> + Send>>;
/// What answers each request.
pub type Handler = Arc<dyn Fn(hyper::Request<Incoming>) -> Answering + Send + Sync>;

/// An answer with `status`, the media type `content_type` and `body`, never cached and with a
/// policy that allows no script.
pub fn answer(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Response {
    let mut response = hyper::Response::new(Whole::new(body.into()));
    *response.status_mut() = hyper::StatusCode::from_u16(status).unwrap_or(hyper::StatusCode::INTERNAL_SERVER_ERROR);
    let headers = response.headers_mut();
    for (name, value) in [
        ("content-type", content_type),
        ("cache-control", "no-store"),
        (
            "content-security-policy",
            "default-src 'none'; img-src data:; style-src 'unsafe-inline'",
        ),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
    ] {
        if let Ok(value) = hyper::header::HeaderValue::from_str(value) {
            headers.insert(name, value);
        }
    }
    response
}

/// A redirect to `location`.
pub fn redirect(location: &str) -> Response {
    let mut response = answer(302, "text/plain", Vec::new());
    if let Ok(value) = hyper::header::HeaderValue::from_str(location) {
        response.headers_mut().insert("location", value);
    }
    response
}

/// Serve one connection.
async fn serve_connection<S>(stream: S, handler: Handler)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let service = service_fn(move |request| {
        let answering = handler(request);
        async move { Ok::<_, Infallible>(answering.await) }
    });
    let _served = hyper::server::conn::http1::Builder::new()
        .serve_connection(TokioIo::new(stream), service)
        .await;
}

/// Serve every connection of `listener` with `handler`, over TLS when `tls` is given.
pub async fn serve(listener: TcpListener, tls: Option<TlsAcceptor>, handler: Handler) {
    loop {
        let Ok((stream, _peer)) = listener.accept().await else {
            continue;
        };
        let handler = Arc::clone(&handler);
        let tls = tls.clone();
        let _connection = tokio::spawn(async move {
            match tls {
                Some(acceptor) => {
                    if let Ok(stream) = acceptor.accept(stream).await {
                        serve_connection(stream, handler).await;
                    }
                }
                None => serve_connection(stream, handler).await,
            }
        });
    }
}

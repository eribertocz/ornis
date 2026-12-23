//! The way through `network.proxy` (CFG-3.2): a TLS connection to the proxy, and in it an HTTP
//! `CONNECT` to the host.

use crate::list::Endpoint;
use std::io::{Error, ErrorKind};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// The longest answer of a proxy that is read.
const LONGEST_ANSWER: usize = 8 * 1024;

/// Ask the proxy at the other end of `stream` for a connection to `endpoint`. The request names
/// the host and nothing else (CFG-3.3).
pub(crate) async fn connect_through<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    endpoint: &Endpoint,
) -> std::io::Result<()> {
    let request = format!("CONNECT {endpoint} HTTP/1.1\r\nHost: {endpoint}\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    stream.flush().await?;
    let mut answer = Vec::new();
    // Byte by byte: what follows the answer already belongs to the host.
    while !answer.ends_with(b"\r\n\r\n") {
        if answer.len() == LONGEST_ANSWER {
            return Err(Error::from(ErrorKind::InvalidData));
        }
        answer.push(stream.read_u8().await?);
    }
    if proxy_accepts(&answer) {
        Ok(())
    } else {
        Err(Error::from(ErrorKind::ConnectionRefused))
    }
}

/// Whether `answer`, the head of an HTTP/1 answer, says that the proxy opened the connection: a
/// status from 200 to 299.
pub fn proxy_accepts(answer: &[u8]) -> bool {
    let line = answer.split(|byte| *byte == b'\r').next().unwrap_or_default();
    let mut parts = line.split(|byte| *byte == b' ');
    let version = parts.next();
    let status = parts.next().unwrap_or_default();
    let http = matches!(version, Some(b"HTTP/1.1" | b"HTTP/1.0"));
    http && status.len() == 3 && status[0] == b'2' && status.iter().all(u8::is_ascii_digit)
}

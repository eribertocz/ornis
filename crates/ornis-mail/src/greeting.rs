//! The connections to a mail server, as the library of SMTP takes them.

use lettre::transport::smtp::client::AsyncTokioStream;
use std::fmt;
use std::io::{Error, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// The most bytes that a mail server may say in one conversation.
const LONGEST: usize = 256 * 1024;

/// A connection: bytes both ways.
pub trait Connection: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Connection for T {}

/// A connection whose other end may say only so much. After STARTTLS a server greets nobody again, so that
/// the greeting that the library waits for is put before what it says.
pub(crate) struct Heard {
    inner: Mutex<Box<dyn Connection>>,
    greeting: &'static [u8],
    left: usize,
}

impl Heard {
    pub(crate) fn new(inner: Box<dyn Connection>, greeting: &'static [u8]) -> Self {
        Self {
            inner: Mutex::new(inner),
            greeting,
            left: LONGEST,
        }
    }

    fn inner(&mut self) -> Pin<&mut Box<dyn Connection>> {
        Pin::new(self.inner.get_mut().unwrap_or_else(PoisonError::into_inner))
    }
}

impl fmt::Debug for Heard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Heard")
    }
}

impl AsyncRead for Heard {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        if !self.greeting.is_empty() {
            let (now, later) = self.greeting.split_at(self.greeting.len().min(buffer.remaining()));
            buffer.put_slice(now);
            self.greeting = later;
            return Poll::Ready(Ok(()));
        }
        let before = buffer.filled().len();
        let read = self.inner().poll_read(context, buffer);
        let heard = buffer.filled().len() - before;
        match self.left.checked_sub(heard) {
            Some(left) => self.left = left,
            None => return Poll::Ready(Err(Error::from(ErrorKind::FileTooLarge))),
        }
        read
    }
}

impl AsyncWrite for Heard {
    fn poll_write(mut self: Pin<&mut Self>, context: &mut Context<'_>, bytes: &[u8]) -> Poll<std::io::Result<usize>> {
        self.inner().poll_write(context, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        self.inner().poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        self.inner().poll_shutdown(context)
    }
}

impl AsyncTokioStream for Heard {
    fn peer_addr(&self) -> std::io::Result<SocketAddr> {
        // The door of the outbound connections chose it: here nobody needs it.
        Ok(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))
    }
}

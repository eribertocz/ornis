//! A connection that is not waited for for ever: whoever reads nothing of what was asked loses it.

use std::io::{Error, ErrorKind, Result};
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Instant, Sleep, sleep};

/// The connection `T`, where a write that takes longer than its patience fails.
pub(crate) struct Patient<T> {
    connection: T,
    patience: Duration,
    /// When what waits to be written has waited for too long.
    end: Pin<Box<Sleep>>,
    is_waiting: bool,
}

impl<T> Patient<T> {
    pub fn new(connection: T, patience: Duration) -> Self {
        Self {
            connection,
            patience,
            end: Box::pin(sleep(patience)),
            is_waiting: false,
        }
    }

    /// The result of a write, or its end.
    fn within<U>(&mut self, context: &mut Context<'_>, written: Poll<Result<U>>) -> Poll<Result<U>> {
        if written.is_ready() {
            self.is_waiting = false;
            return written;
        }
        if !self.is_waiting {
            self.is_waiting = true;
            self.end.as_mut().reset(Instant::now() + self.patience);
        }
        ready!(self.end.as_mut().poll(context));
        self.is_waiting = false;
        Poll::Ready(Err(Error::from(ErrorKind::TimedOut)))
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Patient<T> {
    fn poll_read(mut self: Pin<&mut Self>, context: &mut Context<'_>, buffer: &mut ReadBuf<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.connection).poll_read(context, buffer)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Patient<T> {
    fn poll_write(mut self: Pin<&mut Self>, context: &mut Context<'_>, bytes: &[u8]) -> Poll<Result<usize>> {
        let written = Pin::new(&mut self.connection).poll_write(context, bytes);
        self.within(context, written)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        let flushed = Pin::new(&mut self.connection).poll_flush(context);
        self.within(context, flushed)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        let ended = Pin::new(&mut self.connection).poll_shutdown(context);
        self.within(context, ended)
    }
}

#[cfg(test)]
mod tests {
    use super::Patient;
    use std::io::ErrorKind;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    #[test]
    fn adm_1_4_who_reads_nothing_of_a_long_answer_loses_it() -> std::io::Result<()> {
        // The time of the test passes only when nothing else is left to do, however busy the computer is.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()?;
        runtime.block_on(async {
            let (near, mut far) = duplex(16);
            let mut patient = Patient::new(near, Duration::from_millis(50));
            let written = patient.write_all(&[1; 64]).await;
            assert_eq!(written.map_err(|error| error.kind()), Err(ErrorKind::TimedOut));
            // One that reads in time receives all of it, however long that takes.
            let reading = tokio::spawn(async move {
                let mut all = Vec::new();
                while all.len() < 16 + 64 {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    all.push(far.read_u8().await?);
                }
                Ok::<_, std::io::Error>(all.len())
            });
            patient.write_all(&[2; 64]).await?;
            assert_eq!(reading.await??, 80);
            Ok(())
        })
    }
}

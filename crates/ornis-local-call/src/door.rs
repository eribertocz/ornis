//! The interface of a local call.

use crate::stream::{Pieces, ServeStream};
use std::fmt;
use std::io::{Error, ErrorKind};

/// Why a local call did not end with an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallError {
    /// The other end of the caller does not run as the account of the receiver (ARC-1.4): nothing
    /// was sent.
    Taken,
    /// The caller is none of those that the receiver allows (ARC-1.3): nothing was read.
    Stranger,
    /// The message or the answer has more than [`MESSAGE_LIMIT`](crate::MESSAGE_LIMIT) bytes.
    TooLarge,
    /// The other end closed the connection before the end of a message.
    Closed,
    /// The other end took longer than it may.
    Late,
    /// Nobody receives.
    Absent,
    /// The folder of the socket is one where another account may write (ARC-1.4).
    Unsafe,
    /// Any other failure of the system.
    Failed(ErrorKind),
}

impl From<Error> for CallError {
    fn from(error: Error) -> Self {
        match error.kind() {
            ErrorKind::UnexpectedEof | ErrorKind::BrokenPipe | ErrorKind::ConnectionReset => Self::Closed,
            ErrorKind::TimedOut | ErrorKind::WouldBlock => Self::Late,
            ErrorKind::NotFound | ErrorKind::ConnectionRefused => Self::Absent,
            kind => Self::Failed(kind),
        }
    }
}

impl fmt::Display for CallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Taken => formatter.write_str("another account answers in place of the receiver"),
            Self::Stranger => formatter.write_str("the account of the caller is not the one allowed"),
            Self::TooLarge => formatter.write_str("the message is too large"),
            Self::Closed => formatter.write_str("the other end closed the connection"),
            Self::Late => formatter.write_str("the other end took too long"),
            Self::Absent => formatter.write_str("nobody receives"),
            Self::Unsafe => formatter.write_str("another account may write in the folder of the socket"),
            Self::Failed(kind) => write!(formatter, "the local call failed: {kind}"),
        }
    }
}

impl std::error::Error for CallError {}

/// What a receiver does with a message: its answer.
pub type Serve<'program> = &'program mut dyn FnMut(&[u8]) -> Vec<u8>;

/// Which of those that a receiver allows calls, as the system says it and never the message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallerKind {
    /// The one account of the receiver.
    Account,
    /// An administrator of the computer: root on Linux, an elevated administrator on Windows. Only a receiver that
    /// was made to accept one has such a caller (PRC-5.2).
    Administrator,
}

/// The same, for a receiver that has to know who asks.
pub type ServeCaller<'program> = &'program mut dyn FnMut(CallerKind, &[u8]) -> Vec<u8>;

/// The end that asks.
pub trait Caller: Send + Sync {
    /// Send `message` and wait for its answer. Nothing is sent before the system says that the
    /// other end runs as the account of the receiver.
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError>;

    /// The same, to a receiver that serves with a stream: the pieces of both ends go through `pieces`. An error of
    /// `pieces` ends the call.
    fn call_with(&self, _message: &[u8], _pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        Err(CallError::Failed(ErrorKind::Unsupported))
    }
}

/// The end that answers.
pub trait Receiver: Send {
    /// Wait for the next connection and, when its caller is one of those allowed and its message is
    /// whole and small enough, answer what `serve` gives, which is told who called. Any error belongs
    /// to that connection alone, which is closed with no answer: `serve` was not called, unless the
    /// caller left before its answer.
    fn serve_next_caller(&mut self, serve: ServeCaller<'_>) -> Result<(), CallError>;

    /// The same, with a stream between the message and the answer. The memory of both is overwritten: a key may have
    /// been in them. Whoever calls with [`Caller::call_with`] is served with this.
    fn serve_next_with(&mut self, _serve: ServeStream<'_>) -> Result<(), CallError> {
        Err(CallError::Failed(ErrorKind::Unsupported))
    }

    /// The same, for a receiver that allows only its one account. The call of an administrator is not
    /// answered here, because `serve` would take it for one of that account.
    fn serve_next(&mut self, serve: Serve<'_>) -> Result<(), CallError> {
        let mut is_stranger = false;
        let served = self.serve_next_caller(&mut |caller, message| {
            is_stranger = caller != CallerKind::Account;
            if is_stranger { Vec::new() } else { serve(message) }
        });
        if is_stranger { Err(CallError::Stranger) } else { served }
    }
}

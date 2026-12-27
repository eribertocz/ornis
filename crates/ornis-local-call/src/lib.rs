//! The door of the local calls between the programs of `ornis` (ARC-1.3, ARC-1.4).
//!
//! A program with more rights is a [`Receiver`] and `ornis` a [`Caller`]: one connection carries one
//! message and its answer, each of at most [`MESSAGE_LIMIT`] bytes. Both ends ask the system for
//! the account of the other. The receiver reads nothing of a stranger; the caller sends nothing to
//! one, and its error is [`CallError::Taken`], which `ornis` shows as `notice.local-call-taken`.
//!
//! A receiver allows one account. One that is made with `listen_also_to_administrators` allows the
//! administrators of the computer too, and says which of both called (PRC-5.2, operation 5).
//!
//! A large content travels as a stream of [`Pieces`] between the message and its answer: with
//! [`Caller::call_with`] at one end and [`Receiver::serve_next_with`] at the other.
//!
//! What a message means belongs to the receiver, which keeps its schema beside its code.
#![forbid(unsafe_code)]

#[cfg(any(target_os = "linux", windows))]
mod deadline;
mod door;
mod framing;
mod simulated;
#[cfg(target_os = "linux")]
mod socket;
mod stream;

#[cfg(windows)]
mod pipe;

pub use door::{CallError, Caller, CallerKind, Receiver, Serve, ServeCaller};
pub use framing::{MESSAGE_LIMIT, read_message, write_message};
#[cfg(windows)]
pub use pipe::{PipeCaller, PipeReceiver};
pub use simulated::{SimulatedCaller, SimulatedReceiver, simulated_line};
#[cfg(target_os = "linux")]
pub use socket::{SocketCaller, SocketReceiver};
pub use stream::{Pieces, ServeStream, Stream};

use std::time::Duration;

/// How long a receiver waits for the whole message of a caller, so that a slow one never keeps it.
pub const MESSAGE_TIME: Duration = Duration::from_secs(10);

/// How long a caller waits for an answer: longer than the longest clean stop of a service, 300
/// seconds (DLV-7.3).
pub const ANSWER_TIME: Duration = Duration::from_secs(600);

//! A large content beside a call (ARC-1.3): pieces in both directions, each a message with its own length, before the
//! answer. The receiver leads: it gives a piece, asks for the next one or answers, so neither end ever waits for the
//! other while both write, and a refusal comes at once and not after the whole content.

use crate::door::{CallError, CallerKind};
use crate::framing::{check_size, read_message, write_message};
use crate::{ANSWER_TIME, MESSAGE_TIME};
use std::io::{ErrorKind, Read, Write};
use std::time::Duration;
use zeroize::Zeroizing;

/// The answer comes, and the call ends.
const ANSWER: u8 = 0;
/// A piece for the caller comes.
const GIVEN: u8 = 1;
/// The caller gives its next piece, and an empty one at its end.
const ASKED: u8 = 2;

/// What the caller does with the pieces.
pub trait Pieces {
    /// Take the next piece of the receiver.
    fn take(&mut self, piece: &[u8]) -> std::io::Result<()>;

    /// The next piece for the receiver, of at most [`MESSAGE_LIMIT`](crate::MESSAGE_LIMIT) bytes; an empty one at the end.
    fn give(&mut self) -> std::io::Result<Vec<u8>>;
}

/// What the receiver does with them.
pub trait Stream {
    /// Give the caller a piece of at most [`MESSAGE_LIMIT`](crate::MESSAGE_LIMIT) bytes.
    fn send(&mut self, piece: &[u8]) -> std::io::Result<()>;

    /// Ask the caller for its next piece; an empty one at its end.
    fn receive(&mut self) -> std::io::Result<Vec<u8>>;
}

/// What a receiver does with a message and its stream: its answer.
pub type ServeStream<'program> = &'program mut dyn FnMut(CallerKind, &[u8], &mut dyn Stream) -> Vec<u8>;

/// A connection whose time begins again with each piece.
pub(crate) trait Timed: Read + Write {
    /// From now on it has `time`.
    fn begin_again(&mut self, time: Duration);
}

/// The error of the system that `error` is, for who reads and writes.
fn as_failure(error: CallError) -> std::io::Error {
    let kind = match error {
        CallError::Closed => ErrorKind::BrokenPipe,
        CallError::Late => ErrorKind::TimedOut,
        CallError::TooLarge => ErrorKind::InvalidInput,
        CallError::Failed(kind) => kind,
        CallError::Taken | CallError::Stranger | CallError::Absent | CallError::Unsafe => ErrorKind::Other,
    };
    kind.into()
}

/// The stream of a connection.
struct Connected<'connection>(&'connection mut dyn Timed);

impl Connected<'_> {
    /// Write what `lead` says and `message`.
    fn write(&mut self, lead: u8, message: &[u8]) -> Result<(), CallError> {
        check_size(message)?;
        self.0.begin_again(ANSWER_TIME);
        self.0.write_all(&[lead])?;
        write_message(&mut self.0, message)
    }
}

impl Stream for Connected<'_> {
    fn send(&mut self, piece: &[u8]) -> std::io::Result<()> {
        self.write(GIVEN, piece).map_err(as_failure)
    }

    fn receive(&mut self) -> std::io::Result<Vec<u8>> {
        self.0.begin_again(ANSWER_TIME);
        self.0.write_all(&[ASKED])?;
        self.0.flush()?;
        read_message(&mut self.0).map_err(as_failure)
    }
}

/// Answer the call whose message was read, with its stream. The memory of the message is overwritten: a key may have
/// been in it.
pub(crate) fn answer(
    connection: &mut dyn Timed,
    (caller, message): (CallerKind, Vec<u8>),
    serve: ServeStream<'_>,
) -> Result<(), CallError> {
    let message = Zeroizing::new(message);
    let mut stream = Connected(connection);
    let answer = Zeroizing::new(serve(caller, &message, &mut stream));
    stream.write(ANSWER, &answer)
}

/// Send `message` and follow the receiver until its answer.
pub(crate) fn ask(connection: &mut dyn Timed, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
    connection.begin_again(MESSAGE_TIME);
    write_message(connection, message)?;
    loop {
        connection.begin_again(ANSWER_TIME);
        let mut lead = [0];
        connection.read_exact(&mut lead)?;
        match lead[0] {
            ANSWER => return read_message(connection),
            GIVEN => pieces.take(&read_message(connection)?)?,
            ASKED => write_message(connection, &pieces.give()?)?,
            _ => return Err(CallError::Failed(ErrorKind::InvalidData)),
        }
    }
}

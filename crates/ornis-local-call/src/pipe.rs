//! The local call of Windows: a named pipe made as the first instance or not at all.

use crate::deadline::Deadline;
use crate::door::{CallError, Caller, CallerKind, Receiver, ServeCaller};
use crate::framing::{check_size, read_message, write_message};
use crate::stream::{Pieces, ServeStream, Timed, answer, ask};
use crate::{ANSWER_TIME, MESSAGE_TIME};
use ornis_windows::{Accepted, PipeCallers, PipeEnd, PipeInstance};
use std::io::{ErrorKind, Read, Write};
use std::time::Duration;
use zeroize::Zeroizing;

/// A connection that ends with its deadline.
struct Limited<End> {
    end: End,
    deadline: Deadline,
}

/// What both ends of a pipe do.
trait Bytes {
    fn read_in(&self, bytes: &mut [u8], time: Duration) -> std::io::Result<usize>;
    fn write_in(&self, bytes: &[u8], time: Duration) -> std::io::Result<usize>;
}

impl Bytes for Accepted<'_> {
    fn read_in(&self, bytes: &mut [u8], time: Duration) -> std::io::Result<usize> {
        self.read(bytes, time)
    }

    fn write_in(&self, bytes: &[u8], time: Duration) -> std::io::Result<usize> {
        self.write(bytes, time)
    }
}

impl Bytes for PipeEnd {
    fn read_in(&self, bytes: &mut [u8], time: Duration) -> std::io::Result<usize> {
        self.read(bytes, time)
    }

    fn write_in(&self, bytes: &[u8], time: Duration) -> std::io::Result<usize> {
        self.write(bytes, time)
    }
}

impl<End> Limited<End> {
    fn new(end: End, time: Duration) -> Self {
        Self {
            end,
            deadline: Deadline::after(time),
        }
    }

    fn left(&self) -> std::io::Result<Duration> {
        self.deadline.left().map_err(|_| ErrorKind::TimedOut.into())
    }
}

impl<End: Bytes> Read for Limited<End> {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        match self.end.read_in(bytes, self.left()?) {
            // The other end closed: the end of what it wrote.
            Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(0),
            other => other,
        }
    }
}

impl<End: Bytes> Write for Limited<End> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.end.write_in(bytes, self.left()?)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<End: Bytes + Send> Timed for Limited<End> {
    fn begin_again(&mut self, time: Duration) {
        self.deadline = Deadline::after(time);
    }
}

/// The end that answers.
#[derive(Debug)]
pub struct PipeReceiver {
    pipe: PipeInstance,
    allowed: String,
    administrators: bool,
}

impl PipeReceiver {
    /// Receive at the pipe `name` the calls of the account whose security identifier is `caller`. It
    /// fails when another program already has the name (ARC-1.4).
    pub fn listen(name: &str, caller: &str) -> Result<Self, CallError> {
        Self::listen_to(name, caller, false)
    }

    /// The same, which receives also the calls of the elevated administrators of the computer (PRC-5.2). To one that
    /// is not elevated the pipe does not open.
    pub fn listen_also_to_administrators(name: &str, caller: &str) -> Result<Self, CallError> {
        Self::listen_to(name, caller, true)
    }

    fn listen_to(name: &str, account: &str, administrators: bool) -> Result<Self, CallError> {
        let callers = PipeCallers {
            account,
            administrators,
        };
        Ok(Self {
            pipe: PipeInstance::create(name, callers)?,
            allowed: account.to_owned(),
            administrators,
        })
    }

    /// Which of those allowed is at the other end of `connection`.
    fn caller_of(&self, connection: &Accepted<'_>) -> Result<CallerKind, CallError> {
        if connection.caller()? == self.allowed {
            Ok(CallerKind::Account)
        } else if self.administrators && connection.is_of_an_administrator()? {
            Ok(CallerKind::Administrator)
        } else {
            Err(CallError::Stranger)
        }
    }
}

impl PipeReceiver {
    /// The next connection, with its message and who sent it.
    fn accept(&self) -> Result<(Limited<Accepted<'_>>, CallerKind, Vec<u8>), CallError> {
        let mut stream = Limited::new(self.pipe.accept()?, MESSAGE_TIME);
        // The system names the caller only after a read, so its message is read first; it is not
        // looked at before the account is known.
        let message = read_message(&mut stream).map(Zeroizing::new);
        let caller = self.caller_of(&stream.end)?;
        Ok((stream, caller, std::mem::take(&mut *message?)))
    }
}

impl Receiver for PipeReceiver {
    fn serve_next_caller(&mut self, serve: ServeCaller<'_>) -> Result<(), CallError> {
        let (mut stream, caller, message) = self.accept()?;
        let message = Zeroizing::new(message);
        // A recovery key may be in either.
        let answer = Zeroizing::new(serve(caller, &message));
        drop(message);
        stream.begin_again(MESSAGE_TIME);
        write_message(&mut stream, &answer)?;
        // Ending the connection drops what the caller has not read yet: wait until it closes.
        let _closed = stream.read(&mut [0]);
        Ok(())
    }

    fn serve_next_with(&mut self, serve: ServeStream<'_>) -> Result<(), CallError> {
        let (mut stream, caller, message) = self.accept()?;
        answer(&mut stream, (caller, message), serve)?;
        stream.begin_again(MESSAGE_TIME);
        let _closed = stream.read(&mut [0]);
        Ok(())
    }
}

/// The end that asks.
#[derive(Clone, Debug)]
pub struct PipeCaller {
    name: String,
    receiver: String,
}

impl PipeCaller {
    /// Call at the pipe `name` the receiver whose account has the security identifier `receiver`.
    pub fn new(name: impl Into<String>, receiver: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            receiver: receiver.into(),
        }
    }
}

impl PipeCaller {
    /// A connection for `message`, whose other end runs as the account of the receiver.
    fn connect(&self, message: &[u8]) -> Result<Limited<PipeEnd>, CallError> {
        check_size(message)?;
        let pipe = PipeEnd::open(&self.name, ANSWER_TIME)?;
        if pipe.owner()? != self.receiver {
            return Err(CallError::Taken);
        }
        Ok(Limited::new(pipe, ANSWER_TIME))
    }
}

impl Caller for PipeCaller {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let mut stream = self.connect(message)?;
        write_message(&mut stream, message)?;
        read_message(&mut stream)
    }

    fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        ask(&mut self.connect(message)?, message, pieces)
    }
}

//! The local call of Windows: a named pipe made as the first instance or not at all.

use crate::deadline::Deadline;
use crate::door::{CallError, Caller, Receiver, Serve};
use crate::framing::{check_size, read_message, write_message};
use crate::{ANSWER_TIME, MESSAGE_TIME};
use ornis_windows::{Accepted, PipeEnd, PipeInstance};
use std::io::{ErrorKind, Read, Write};
use std::time::Duration;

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

/// The end that answers.
#[derive(Debug)]
pub struct PipeReceiver {
    pipe: PipeInstance,
    allowed: String,
}

impl PipeReceiver {
    /// Receive at the pipe `name` the calls of the account whose security identifier is `caller`. It
    /// fails when another program already has the name (ARC-1.4).
    pub fn listen(name: &str, caller: &str) -> Result<Self, CallError> {
        Ok(Self {
            pipe: PipeInstance::create(name, caller)?,
            allowed: caller.to_owned(),
        })
    }
}

impl Receiver for PipeReceiver {
    fn serve_next(&mut self, serve: Serve<'_>) -> Result<(), CallError> {
        let mut stream = Limited::new(self.pipe.accept()?, MESSAGE_TIME);
        // The system names the caller only after a read, so its message is read first; it is not
        // looked at before the account is known.
        let message = read_message(&mut stream);
        if stream.end.caller()? != self.allowed {
            return Err(CallError::Stranger);
        }
        let answer = serve(&message?);
        stream.deadline = Deadline::after(MESSAGE_TIME);
        write_message(&mut stream, &answer)?;
        // Ending the connection drops what the caller has not read yet: wait until it closes.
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

impl Caller for PipeCaller {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        check_size(message)?;
        let pipe = PipeEnd::open(&self.name, ANSWER_TIME)?;
        if pipe.owner()? != self.receiver {
            return Err(CallError::Taken);
        }
        let mut stream = Limited::new(pipe, ANSWER_TIME);
        write_message(&mut stream, message)?;
        read_message(&mut stream)
    }
}

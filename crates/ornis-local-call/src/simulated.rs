//! A line in memory, for tests, whose two ends run as the accounts that the test says (ARC-2.2).

use crate::door::{CallError, Caller, CallerKind, Receiver, ServeCaller};
use crate::framing::{read_message, write_message};
use crate::stream::{Pieces, ServeStream, Timed, answer, ask};
use std::io::{ErrorKind, Read, Write};
use std::sync::mpsc::{Receiver as Queue, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// One end of a connection in memory.
pub(crate) struct End {
    /// Before `written`, because it goes first: whoever reads that the other end is gone can write nothing to it any more.
    others: Queue<Vec<u8>>,
    written: Sender<Vec<u8>>,
    /// What arrived and was not read yet.
    left: Vec<u8>,
}

impl End {
    pub(crate) fn pair() -> (Self, Self) {
        let ((one, others_of_two), (two, others_of_one)) = (channel(), channel());
        let end = |written, others| Self {
            written,
            others,
            left: Vec::new(),
        };
        (end(one, others_of_one), end(two, others_of_two))
    }
}

impl Read for End {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        while self.left.is_empty() {
            // The other end is gone: the end of what it wrote.
            let Ok(arrived) = self.others.recv() else { return Ok(0) };
            self.left = arrived;
        }
        let read = self.left.as_slice().read(bytes)?;
        self.left.drain(..read);
        Ok(read)
    }
}

impl Write for End {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let sent = self.written.send(bytes.to_vec());
        sent.map(|()| bytes.len()).map_err(|_| ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Timed for End {
    fn begin_again(&mut self, _: Duration) {}
}

/// A connection: the account of its caller, and the end of the receiver.
struct Connection {
    account: String,
    end: End,
}

/// The end that asks, in memory.
pub struct SimulatedCaller {
    account: String,
    expected: String,
    receiver: String,
    connections: Mutex<Sender<Connection>>,
}

/// The end that answers, in memory.
pub struct SimulatedReceiver {
    allowed: String,
    administrator: Option<String>,
    connections: Queue<Connection>,
}

/// A line whose caller runs as `caller.0` and expects a receiver that runs as `caller.1`, and whose
/// receiver runs as `receiver.0` and allows only a caller that runs as `receiver.1`.
pub fn simulated_line(caller: (&str, &str), receiver: (&str, &str)) -> (SimulatedCaller, SimulatedReceiver) {
    let (sender, connections) = channel();
    let asking = SimulatedCaller {
        account: caller.0.to_owned(),
        expected: caller.1.to_owned(),
        receiver: receiver.0.to_owned(),
        connections: Mutex::new(sender),
    };
    let answering = SimulatedReceiver {
        allowed: receiver.1.to_owned(),
        administrator: None,
        connections,
    };
    (asking, answering)
}

impl SimulatedReceiver {
    /// The same, which also allows the administrator of the computer, whose account is `account`.
    pub fn and_administrator(mut self, account: &str) -> Self {
        self.administrator = Some(account.to_owned());
        self
    }

    /// The next connection, and who is at its other end.
    fn accept(&self) -> Result<(CallerKind, End), CallError> {
        let connection = self.connections.recv().map_err(|_| CallError::Absent)?;
        if connection.account == self.allowed {
            Ok((CallerKind::Account, connection.end))
        } else if self.administrator.as_ref() == Some(&connection.account) {
            Ok((CallerKind::Administrator, connection.end))
        } else {
            Err(CallError::Stranger)
        }
    }
}

impl SimulatedCaller {
    fn connect(&self) -> Result<End, CallError> {
        if self.receiver != self.expected {
            return Err(CallError::Taken);
        }
        let (own, end) = End::pair();
        let account = self.account.clone();
        let connections = self.connections.lock().unwrap_or_else(PoisonError::into_inner);
        connections
            .send(Connection { account, end })
            .map_err(|_| CallError::Absent)?;
        Ok(own)
    }

    /// Send `bytes` as they are, which a caller that does not keep the form of a message may do.
    pub fn call_raw(&self, bytes: &[u8]) -> Result<Vec<u8>, CallError> {
        let mut end = self.connect()?;
        end.write_all(bytes)?;
        // It writes nothing more.
        end.written = channel().0;
        read_message(&mut end)
    }
}

impl Caller for SimulatedCaller {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let mut bytes = Vec::new();
        write_message(&mut bytes, message)?;
        self.call_raw(&bytes)
    }

    fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        crate::framing::check_size(message)?;
        ask(&mut self.connect()?, message, pieces)
    }
}

impl Receiver for SimulatedReceiver {
    fn serve_next_caller(&mut self, serve: ServeCaller<'_>) -> Result<(), CallError> {
        let (caller, mut end) = self.accept()?;
        let message = read_message(&mut end)?;
        write_message(&mut end, &serve(caller, &message))
    }

    fn serve_next_with(&mut self, serve: ServeStream<'_>) -> Result<(), CallError> {
        let (caller, mut end) = self.accept()?;
        let message = read_message(&mut end)?;
        answer(&mut end, (caller, message), serve)
    }
}

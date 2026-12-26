//! A line in memory, for tests, whose two ends run as the accounts that the test says (ARC-2.2).

use crate::door::{CallError, Caller, CallerKind, Receiver, ServeCaller};
use crate::framing::{read_message, write_message};
use std::sync::mpsc::{Receiver as Queue, Sender, channel};
use std::sync::{Mutex, PoisonError};

/// A connection: the account of its caller, what it wrote, and where the answer goes.
struct Connection {
    account: String,
    written: Vec<u8>,
    answer: Sender<Vec<u8>>,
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
}

impl SimulatedCaller {
    /// Send `bytes` as they are, which a caller that does not keep the form of a message may do.
    pub fn call_raw(&self, bytes: &[u8]) -> Result<Vec<u8>, CallError> {
        if self.receiver != self.expected {
            return Err(CallError::Taken);
        }
        let (answer, answers) = channel();
        let connection = Connection {
            account: self.account.clone(),
            written: bytes.to_vec(),
            answer,
        };
        let connections = self.connections.lock().unwrap_or_else(PoisonError::into_inner);
        connections.send(connection).map_err(|_| CallError::Absent)?;
        drop(connections);
        let answer = answers.recv().map_err(|_| CallError::Closed)?;
        read_message(&mut answer.as_slice())
    }
}

impl Caller for SimulatedCaller {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let mut bytes = Vec::new();
        write_message(&mut bytes, message)?;
        self.call_raw(&bytes)
    }
}

impl Receiver for SimulatedReceiver {
    fn serve_next_caller(&mut self, serve: ServeCaller<'_>) -> Result<(), CallError> {
        let connection = self.connections.recv().map_err(|_| CallError::Absent)?;
        let caller = if connection.account == self.allowed {
            CallerKind::Account
        } else if self.administrator.as_ref() == Some(&connection.account) {
            CallerKind::Administrator
        } else {
            return Err(CallError::Stranger);
        };
        let message = read_message(&mut connection.written.as_slice())?;
        let mut answer = Vec::new();
        write_message(&mut answer, &serve(caller, &message))?;
        connection.answer.send(answer).map_err(|_| CallError::Closed)
    }
}

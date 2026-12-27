//! The door to a time-stamping service.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

/// Why a service gave no answer that can be looked at. It says nothing of what it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    /// It could not be reached, or did not end in time.
    Silent,
    /// Its answer is longer than one may be.
    TooLong,
    /// It answered with another status of HTTP than 200; a redirect too, which nobody follows.
    Status(u16),
}

impl fmt::Display for NoAnswer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Silent => formatter.write_str("the service does not answer"),
            Self::TooLong => formatter.write_str("the answer is too long"),
            Self::Status(status) => write!(formatter, "the service answered with the status {status}"),
        }
    }
}

impl std::error::Error for NoAnswer {}

/// The time-stamping services that the person chose, by their addresses.
pub trait TimeStamping: Send + Sync {
    /// Ask the service at `address` the `question`, in DER: the bytes of its answer, at most
    /// [`LONGEST_ANSWER`](crate::LONGEST_ANSWER), which nobody checked.
    fn ask(&self, address: &str, question: &[u8]) -> Result<Vec<u8>, NoAnswer>;
}

/// What a service in memory does with a question.
type Answers = Arc<dyn Fn(&str, &[u8]) -> Result<Vec<u8>, NoAnswer> + Send + Sync>;

/// Services in memory, for tests. Its copies are the same.
#[derive(Clone)]
pub struct SimulatedTimeStamping {
    answers: Answers,
    asked: Arc<Mutex<Vec<String>>>,
}

impl SimulatedTimeStamping {
    /// Those that do `answers` with an address and a question.
    pub fn new(answers: impl Fn(&str, &[u8]) -> Result<Vec<u8>, NoAnswer> + Send + Sync + 'static) -> Self {
        Self {
            answers: Arc::new(answers),
            asked: Arc::default(),
        }
    }

    /// The addresses that were asked since the last call, in order.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl TimeStamping for SimulatedTimeStamping {
    fn ask(&self, address: &str, question: &[u8]) -> Result<Vec<u8>, NoAnswer> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(address.to_owned());
        drop(asked);
        (self.answers)(address, question)
    }
}

//! The door that sends a notice by mail (NTC-1.2). Its real implementation belongs to the issue
//! of identity and people; here is the interface and the one for tests.

use crate::person::Person;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

/// The mail could not be sent; it is tried again later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MailError;

impl fmt::Display for MailError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the mail could not be sent")
    }
}

impl std::error::Error for MailError {}

/// Sends mail through the mail server of the customer.
pub trait Mail: Send + Sync {
    /// Send `text` to `person`.
    fn send(&self, person: &Person, text: &str) -> Result<(), MailError>;
}

#[derive(Debug, Default)]
struct Sent {
    mail: Vec<(Person, String)>,
    fail: bool,
}

/// The mail a test sends, kept in memory. Its copies share the same mail.
#[derive(Clone, Debug, Default)]
pub struct MemoryMail {
    state: Arc<Mutex<Sent>>,
}

impl MemoryMail {
    /// Every mail sent so far.
    pub fn sent(&self) -> Vec<(Person, String)> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).mail.clone()
    }

    /// Whether the next mails fail.
    pub fn fail(&self, fail: bool) {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).fail = fail;
    }
}

impl Mail for MemoryMail {
    fn send(&self, person: &Person, text: &str) -> Result<(), MailError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.fail {
            return Err(MailError);
        }
        state.mail.push((person.clone(), text.to_owned()));
        Ok(())
    }
}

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

/// What a mail says. It holds no link of `ornis` but that of an invitation (ACS-6.2).
#[derive(Clone, PartialEq, Eq)]
pub struct Letter {
    /// Its subject.
    pub subject: String,
    /// Its text.
    pub text: String,
}

impl fmt::Debug for Letter {
    /// Without its text, which may hold a link (IDP-8.4).
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Letter({})", self.subject)
    }
}

/// Sends mail through the mail server of the customer.
pub trait Mail: Send + Sync {
    /// Send `letter` to `person`. One without an address receives none, which is an error too.
    fn send(&self, person: &Person, letter: &Letter) -> Result<(), MailError>;
}

#[derive(Debug, Default)]
struct Sent {
    mail: Vec<(Person, Letter)>,
    fail: bool,
}

/// The mail a test sends, kept in memory. Its copies share the same mail.
#[derive(Clone, Debug, Default)]
pub struct MemoryMail {
    state: Arc<Mutex<Sent>>,
}

impl MemoryMail {
    /// Every mail sent so far.
    pub fn sent(&self) -> Vec<(Person, Letter)> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).mail.clone()
    }

    /// Whether the next mails fail.
    pub fn fail(&self, fail: bool) {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).fail = fail;
    }
}

impl Mail for MemoryMail {
    fn send(&self, person: &Person, letter: &Letter) -> Result<(), MailError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.fail {
            return Err(MailError);
        }
        state.mail.push((person.clone(), letter.clone()));
        Ok(())
    }
}

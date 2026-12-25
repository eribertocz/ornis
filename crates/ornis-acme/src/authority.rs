//! What an authority does, whoever it is.

use std::fmt;
use std::time::{Duration, SystemTime};
use zeroize::Zeroizing;

/// The account of an installation in one authority. It has no name and no mail address (NET-3.9, 1).
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    /// Its address, which the authority gave.
    pub address: String,
    /// Its key, PKCS #8 in PEM.
    pub key: Zeroizing<String>,
}

impl fmt::Debug for Account {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Account({})", self.address)
    }
}

/// Why the authority did not do what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcmeError {
    /// It did not answer, or not as an authority does.
    Unreachable,
    /// It refused the name or the account, or gave an address that is not its own.
    Refused,
    /// It has new terms, which a person has to accept.
    Terms,
    /// It asks to wait: nothing is asked before this instant.
    Limit(SystemTime),
    /// It does not know this order, or no longer.
    Gone,
}

impl fmt::Display for AcmeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unreachable => "acme-unreachable",
            Self::Refused => "acme-refused",
            Self::Terms => "acme-terms",
            Self::Limit(_) => "acme-limit",
            Self::Gone => "acme-order-gone",
        })
    }
}

impl std::error::Error for AcmeError {}

/// What an order waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderStep {
    /// The value of the record that proves the name (DNS-01), and that the authority looks at it.
    Challenge {
        /// The value.
        value: String,
    },
    /// The authority, which looks at the record.
    Checking,
    /// The request of the certificate.
    Ready,
    /// The authority, which makes the certificate.
    Issuing,
    /// Nothing: the certificate is there.
    Issued,
    /// Nothing: the name was not proved, or the order ended.
    Failed,
}

/// When the authority wants a certificate to be renewed (RFC 9773).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// The first moment.
    pub start: SystemTime,
    /// The last one, after the first.
    pub end: SystemTime,
    /// How long until it is asked again, when the authority says it.
    pub ask_again: Option<Duration>,
}

/// A public authority. No call waits for it to end something: the caller looks again.
pub trait AcmeAuthority: Send + Sync {
    /// The address of the terms that it has now, if it has any.
    fn terms(&self) -> Result<Option<String>, AcmeError>;

    /// Make an account for somebody who accepted the terms: with a new key, or with that of `known`, which the authority
    /// may still have and then stays the same account.
    fn register(&self, known: Option<&Account>) -> Result<Account, AcmeError>;

    /// Ask for a certificate for `name` alone: the address of the order. `replaces` is the certificate in use, a leaf and
    /// its intermediates in PEM, which the new one is told to replace when the authority understands it (NET-3.10).
    fn order(&self, account: &Account, name: &str, replaces: Option<&str>) -> Result<String, AcmeError>;

    /// What the order at the address `order` waits for now.
    fn look(&self, account: &Account, order: &str) -> Result<OrderStep, AcmeError>;

    /// Say that the record is there.
    fn answer(&self, account: &Account, order: &str) -> Result<(), AcmeError>;

    /// Give the request `request`, in PEM, for a certificate.
    fn finalize(&self, account: &Account, order: &str, request: &str) -> Result<(), AcmeError>;

    /// The certificate and its intermediates, in PEM, as the authority gives them.
    fn certificate(&self, account: &Account, order: &str) -> Result<String, AcmeError>;

    /// The window of the renewal of `certificate`, a leaf and its intermediates in PEM: `None` when the authority offers
    /// none, or what it answers has no sense.
    fn window(&self, certificate: &str) -> Result<Option<Window>, AcmeError>;
}

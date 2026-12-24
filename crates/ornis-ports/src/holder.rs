//! The interface of the ports of a computer, and what holds one.

use std::fmt;
use std::io::ErrorKind;

/// The longest name that is shown.
const NAME_LENGTH: usize = 64;

/// What listens on a port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// The name of its service, or else of its program, when the system tells it.
    pub name: Option<String>,
    /// Whether it is a service of the installation.
    pub is_own: bool,
}

/// Why the ports could not be looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortsError(pub ErrorKind);

impl From<std::io::Error> for PortsError {
    fn from(error: std::io::Error) -> Self {
        Self(error.kind())
    }
}

impl fmt::Display for PortsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the ports of the computer cannot be read: {}", self.0)
    }
}

impl std::error::Error for PortsError {}

/// The ports of a computer.
pub trait Ports: Send + Sync {
    /// What listens on the port `port` of TCP, on any address, or `None` when nothing does.
    fn holder(&self, port: u16) -> Result<Option<Holder>, PortsError>;
}

/// `name` as a person may read it, or `None` when nothing is left: whoever wrote a program chose it, so it
/// holds no control character, no other direction of writing and no long text.
pub fn shown(name: &str) -> Option<String> {
    let is_plain = |letter: &char| letter.is_alphanumeric() || " .-_+()&'@".contains(*letter);
    let name: String = name.chars().filter(is_plain).take(NAME_LENGTH).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

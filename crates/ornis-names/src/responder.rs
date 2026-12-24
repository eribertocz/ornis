//! The interface of an mDNS responder: the system's, or the own one (NET-2.1, TEC-2).

use crate::ServiceName;
use std::fmt;
use std::net::IpAddr;

/// Which responder registered the names (PRT-4.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResponderKind {
    /// Avahi, over D-Bus, on Linux.
    Avahi,
    /// mDNSResponder, on macOS.
    MdnsResponder,
    /// The own responder (`mdns-sd`), where no system responder runs and on Windows (TEC-2).
    Own,
}

impl ResponderKind {
    /// Whether this is a responder of the system.
    pub const fn is_system(self) -> bool {
        !matches!(self, Self::Own)
    }

    /// A stable identifier of the responder, such as `avahi`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Avahi => "avahi",
            Self::MdnsResponder => "mdnsresponder",
            Self::Own => "mdns-sd",
        }
    }
}

/// A failure of the responder itself, not a decision about a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResponderError {
    kind: ResponderKind,
    operation: Operation,
}

/// What the responder was asked when it failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Starting the responder or connecting to it.
    Start,
    /// Asking which device answers a name.
    Query,
    /// Registering a name.
    Register,
}

impl ResponderError {
    /// A failure of `kind` while doing `operation`.
    pub const fn new(kind: ResponderKind, operation: Operation) -> Self {
        Self { kind, operation }
    }

    /// The responder that failed.
    pub const fn kind(&self) -> ResponderKind {
        self.kind
    }

    /// What the responder was asked.
    pub const fn operation(&self) -> Operation {
        self.operation
    }
}

impl fmt::Display for ResponderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {:?}", self.kind.as_str(), self.operation)
    }
}

impl std::error::Error for ResponderError {}

/// Why a name was not registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterFailure {
    /// Another device answers the name: the responder found the conflict while probing.
    Conflict,
    /// The responder failed.
    Responder(ResponderError),
}

/// A name kept on the network: dropping it removes the name.
pub trait Registration: Send {}

/// An mDNS responder: it tells which device answers a name, and registers names.
pub trait Responder {
    /// Which responder this is.
    fn kind(&self) -> ResponderKind;

    /// The address of the device that answers `name`, if one does.
    fn answering_address(&self, name: &ServiceName) -> Result<Option<IpAddr>, ResponderError>;

    /// Register `name` for `addresses`. The responder never takes another name in its place.
    fn register(&self, name: &ServiceName, addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure>;

    /// Stop it, once its registrations are dropped. One of the system goes on without this program.
    fn close(&self) {}
}

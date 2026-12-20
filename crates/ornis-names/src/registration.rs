//! The registration of the names of an installation (NET-2.1, NET-2.2).

use crate::{RegisterFailure, Registration, Responder, ResponderError, ResponderKind, ServiceName};
use std::fmt;
use std::net::IpAddr;

/// The code of a name another device answers (NET-2.2).
pub const NAME_TAKEN: &str = "ORN_NET_NAME_TAKEN";

/// The names of the installation, kept on the network while this value lives.
pub struct Registrations {
    kind: ResponderKind,
    names: Vec<ServiceName>,
    held: Vec<Box<dyn Registration>>,
}

impl Registrations {
    /// The responder that registered the names (PRT-4.2).
    pub const fn kind(&self) -> ResponderKind {
        self.kind
    }

    /// The names registered, in the order they were given.
    pub fn names(&self) -> &[ServiceName] {
        &self.names
    }

    /// Remove every name from the network.
    pub fn unregister(self) {
        drop(self.held);
    }
}

impl fmt::Debug for Registrations {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Registrations")
            .field("kind", &self.kind)
            .field("names", &self.names)
            .finish()
    }
}

/// Why the names were not registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NamesError {
    /// Another device answers `name` (NET-2.2, `ORN_NET_NAME_TAKEN`). The name is not renamed;
    /// `address` is the address of that device, when the responder gives one.
    NameTaken {
        /// The name another device answers.
        name: ServiceName,
        /// The address of that device.
        address: Option<IpAddr>,
    },
    /// The responder failed.
    Responder(ResponderError),
}

impl NamesError {
    /// The code of the registry, when the failure has one.
    pub const fn code(&self) -> Option<&'static str> {
        match self {
            Self::NameTaken { .. } => Some(NAME_TAKEN),
            Self::Responder(_) => None,
        }
    }
}

impl fmt::Display for NamesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NameTaken { name, .. } => write!(formatter, "{NAME_TAKEN} {name}"),
            Self::Responder(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for NamesError {}

/// Register every name of `names` for `addresses` through `responder`, in order.
///
/// A name that another device answers is never renamed (NET-2.2): the registration stops with
/// [`NamesError::NameTaken`] and every name already registered is removed again. An answer from
/// one of `addresses` is this computer's own, not another device's.
pub fn register_names(
    responder: &dyn Responder,
    names: &[ServiceName],
    addresses: &[IpAddr],
) -> Result<Registrations, NamesError> {
    let mut held = Vec::with_capacity(names.len());
    for name in names {
        if let Some(address) = other_device(responder, name, addresses)? {
            return Err(NamesError::NameTaken {
                name: name.clone(),
                address: Some(address),
            });
        }
        match responder.register(name, addresses) {
            Ok(registration) => held.push(registration),
            Err(RegisterFailure::Conflict) => {
                drop(held);
                let address = other_device(responder, name, addresses).ok().flatten();
                return Err(NamesError::NameTaken {
                    name: name.clone(),
                    address,
                });
            }
            Err(RegisterFailure::Responder(error)) => return Err(NamesError::Responder(error)),
        }
    }
    Ok(Registrations {
        kind: responder.kind(),
        names: names.to_vec(),
        held,
    })
}

/// The address of another device that answers `name`, if one does.
fn other_device(
    responder: &dyn Responder,
    name: &ServiceName,
    addresses: &[IpAddr],
) -> Result<Option<IpAddr>, NamesError> {
    let answer = responder.answering_address(name).map_err(NamesError::Responder)?;
    Ok(answer.filter(|address| !addresses.contains(address)))
}

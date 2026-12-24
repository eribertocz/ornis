//! The interface of what operation 4 and operation 10 do with the network (PRC-5.2, PRC-7.8). The
//! issue of the network gives its implementation.

use crate::message::Address;
use ornis_services::{Power, SystemError};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Why the network did not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetworkError {
    /// This version has no implementation.
    NotInThisVersion,
    /// The address, a range, a port or the root is not one of this installation.
    Refused,
    /// The system failed.
    System(SystemError),
}

impl From<SystemError> for NetworkError {
    fn from(error: SystemError) -> Self {
        Self::System(error)
    }
}

/// The root of the local authority in the system, and the firewall.
pub trait Network: Send + Sync {
    /// Trust the root and write the rules of `address`, after checking each part.
    fn prepare(&self, address: &Address) -> Result<(), NetworkError>;

    /// Refuse every other computer on the ports of the module `service`.
    fn close(&self, service: &str) -> Result<(), NetworkError>;

    /// Let the devices of the installation arrive again at the module `service`.
    fn open(&self, service: &str) -> Result<(), NetworkError>;

    /// The modules that are closed.
    fn closed(&self) -> Result<BTreeSet<String>, NetworkError>;

    /// Remove the root and every rule. Without any, it is done.
    fn clear(&self) -> Result<(), NetworkError>;
}

/// No network yet: nothing is opened nor trusted, so whatever needs it is refused.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoNetwork;

impl Network for NoNetwork {
    fn prepare(&self, _address: &Address) -> Result<(), NetworkError> {
        Err(NetworkError::NotInThisVersion)
    }

    fn close(&self, _service: &str) -> Result<(), NetworkError> {
        Err(NetworkError::NotInThisVersion)
    }

    fn open(&self, _service: &str) -> Result<(), NetworkError> {
        Err(NetworkError::NotInThisVersion)
    }

    fn closed(&self) -> Result<BTreeSet<String>, NetworkError> {
        Ok(BTreeSet::new())
    }

    fn clear(&self) -> Result<(), NetworkError> {
        Ok(())
    }
}

/// A network in memory, for tests.
#[derive(Clone, Debug, Default)]
pub struct SimulatedNetwork {
    power: Power,
    closed: Arc<Mutex<BTreeSet<String>>>,
    prepared: Arc<Mutex<Option<Address>>>,
}

impl SimulatedNetwork {
    /// A network without rules, in the computer of `power`.
    pub fn new(power: Power) -> Self {
        Self {
            power,
            ..Self::default()
        }
    }

    fn names(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.closed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn address(&self) -> MutexGuard<'_, Option<Address>> {
        self.prepared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The names of the modules that are closed, in order.
    pub fn names_closed(&self) -> Vec<String> {
        self.names().iter().cloned().collect()
    }

    /// The address that was prepared.
    pub fn prepared(&self) -> Option<Address> {
        self.address().clone()
    }
}

impl Network for SimulatedNetwork {
    fn prepare(&self, address: &Address) -> Result<(), NetworkError> {
        if address.ports.is_empty() {
            return Err(NetworkError::Refused);
        }
        Ok(self.power.change(|| {
            *self.address() = Some(address.clone());
            Ok(())
        })?)
    }

    fn close(&self, service: &str) -> Result<(), NetworkError> {
        Ok(self.power.change(|| {
            self.names().insert(service.to_owned());
            Ok(())
        })?)
    }

    fn open(&self, service: &str) -> Result<(), NetworkError> {
        Ok(self.power.change(|| {
            self.names().remove(service);
            Ok(())
        })?)
    }

    fn closed(&self) -> Result<BTreeSet<String>, NetworkError> {
        Ok(self.names().clone())
    }

    fn clear(&self) -> Result<(), NetworkError> {
        Ok(self.power.change(|| {
            self.names().clear();
            *self.address() = None;
            Ok(())
        })?)
    }
}

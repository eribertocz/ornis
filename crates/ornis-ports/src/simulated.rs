//! The ports of a computer in memory, for tests.

use crate::holder::{Holder, Ports, PortsError};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The ports in memory. Their copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedPorts {
    held: Arc<Mutex<BTreeMap<u16, Holder>>>,
    unreadable: Arc<Mutex<bool>>,
}

impl SimulatedPorts {
    fn held(&self) -> MutexGuard<'_, BTreeMap<u16, Holder>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Let `holder` listen on `port`.
    pub fn hold(&self, port: u16, holder: Holder) {
        self.held().insert(port, holder);
    }

    /// Let nobody listen on `port`.
    pub fn free(&self, port: u16) {
        self.held().remove(&port);
    }

    /// Let nobody know, or know again, who listens.
    pub fn hide(&self, is_hidden: bool) {
        *self.unreadable.lock().unwrap_or_else(PoisonError::into_inner) = is_hidden;
    }
}

impl Ports for SimulatedPorts {
    fn holder(&self, port: u16) -> Result<Option<Holder>, PortsError> {
        if *self.unreadable.lock().unwrap_or_else(PoisonError::into_inner) {
            return Err(PortsError(ErrorKind::PermissionDenied));
        }
        Ok(self.held().get(&port).cloned())
    }
}

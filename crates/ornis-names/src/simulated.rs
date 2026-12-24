//! A local network in memory, with its devices and their names, for tests.

use crate::publisher::{SharedResponder, StartResponder};
use crate::{
    NameQuestion, Operation, OwnAddress, Proof, RegisterFailure, Registration, Responder, ResponderError,
    ResponderKind, ServiceName,
};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What the network has.
#[derive(Debug, Default)]
struct State {
    /// Every name that is answered, with its registration, the device and the address given.
    answered: Vec<(u64, String, IpAddr)>,
    last: u64,
    fails: bool,
}

/// A local network. Its copies are the same network.
#[derive(Clone, Debug, Default)]
pub struct SimulatedNetwork(Arc<Mutex<State>>);

impl SimulatedNetwork {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A device at `address` answers `host` while the result is kept.
    pub fn answer(&self, host: &str, address: IpAddr) -> Box<dyn Registration> {
        let mut state = self.state();
        state.last += 1;
        let number = state.last;
        state.answered.push((number, host.to_owned(), address));
        Box::new(Answering {
            network: self.clone(),
            number,
        })
    }

    /// The addresses that a device of the network hears for `host`.
    pub fn heard(&self, host: &str) -> Vec<IpAddr> {
        let state = self.state();
        let of_host = state.answered.iter().filter(|(_, answered, _)| answered == host);
        of_host.map(|(_, _, address)| *address).collect()
    }

    /// Forget every name, as when the computer sleeps and the devices drop what they knew.
    pub fn forget(&self) {
        self.state().answered.clear();
    }

    /// Let the responders fail from now on, or work again.
    pub fn set_failing(&self, fails: bool) {
        self.state().fails = fails;
    }
}

/// A name that is answered.
struct Answering {
    network: SimulatedNetwork,
    number: u64,
}

impl Registration for Answering {}

impl Drop for Answering {
    fn drop(&mut self) {
        self.network
            .state()
            .answered
            .retain(|(number, ..)| *number != self.number);
    }
}

impl Responder for SimulatedNetwork {
    fn kind(&self) -> ResponderKind {
        ResponderKind::Own
    }

    fn answering_address(&self, name: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        if self.state().fails {
            return Err(ResponderError::new(ResponderKind::Own, Operation::Query));
        }
        Ok(self.heard(&name.host()).first().copied())
    }

    fn register(&self, name: &ServiceName, addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        let failure = ResponderError::new(ResponderKind::Own, Operation::Register);
        if self.state().fails {
            return Err(RegisterFailure::Responder(failure));
        }
        if self.heard(&name.host()).iter().any(|heard| !addresses.contains(heard)) {
            return Err(RegisterFailure::Conflict);
        }
        let address = addresses.first().ok_or(RegisterFailure::Responder(failure))?;
        Ok(self.answer(&name.host(), *address))
    }
}

impl StartResponder for SimulatedNetwork {
    fn start(&self, _own: OwnAddress) -> Result<SharedResponder, ResponderError> {
        if self.state().fails {
            return Err(ResponderError::new(ResponderKind::Own, Operation::Start));
        }
        Ok(Box::new(self.clone()))
    }
}

impl NameQuestion for SimulatedNetwork {
    fn prove(&self, host: &str, address: IpAddr) -> Proof {
        let heard = self.heard(host);
        match heard.iter().find(|heard| **heard != address) {
            Some(other) => Proof::Taken(*other),
            None if heard.is_empty() => Proof::Silent,
            None => Proof::Answered,
        }
    }
}

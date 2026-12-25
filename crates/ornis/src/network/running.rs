//! The network while the program runs: the watch of its address, and the services that have to take a new certificate.

use crate::domain::{DomainWatch, Restarts};
use crate::network::address::Address;
use crate::network::{Background, NetworkWatch, start};
use crate::run::Parts;
use crate::state::State;
use ornis_clock::{HourOfDay, Zone};
use ornis_configuration::Configuration;
use ornis_schedule::QuietTime;
use std::time::SystemTime;

/// The watch of the address in its thread, and what follows it.
pub struct RunningNetwork {
    watch: Background,
    restarts: Restarts,
    hour: HourOfDay,
}

impl RunningNetwork {
    /// The network of `configuration`, when it has an address and the office door.
    pub fn start(configuration: &Configuration, parts: &Parts) -> Option<Self> {
        let office = parts.office.clone()?;
        Some(Self {
            watch: watch(configuration, parts)?,
            restarts: Restarts::new(office, parts.randomness.clone()),
            hour: configuration.quiet_hour,
        })
    }

    /// Change the notices of `state` with what was found, and let each service take its new certificate.
    pub fn follow(&self, state: &mut State, now: SystemTime, zone: &Zone) {
        let quiet = QuietTime { hour: self.hour, zone };
        let renewed = self.watch.apply(&mut state.board, now);
        self.restarts.follow(&renewed, state, now, quiet);
    }
}

/// The watch of the address of `configuration`, with a domain or without one.
fn watch(configuration: &Configuration, parts: &Parts) -> Option<Background> {
    let (office, doors) = (parts.office.clone()?, parts.network.clone()?);
    let (clock, randomness) = (parts.clock.clone(), parts.randomness.clone());
    // Without a thread nothing of the network is watched; the services go on.
    if let Some(address) = Address::of_domain(configuration) {
        let domain = ornis_certificates::Address::parse(&configuration.address.domain.as_ref()?.to_string())?;
        return start(DomainWatch::new(
            (address, domain),
            office,
            doors.ports,
            clock,
            randomness,
        ))
        .ok();
    }
    let address = Address::of(configuration)?;
    let monotonic = parts.monotonic.clone();
    start(NetworkWatch::new(address, office, doors, clock, monotonic, randomness)).ok()
}

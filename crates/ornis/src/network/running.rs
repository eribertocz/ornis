//! The network while the program runs: the watch of its address, and the services that have to take a new certificate.

use crate::domain::{DomainWatch, OwnDomain, Restarts};
use crate::network::address::Address;
use crate::network::guide::Guide;
use crate::network::{Background, NamesAssistant, NetworkWatch, start};
use crate::run::Parts;
use crate::state::State;
use ornis_clock::{HourOfDay, Zone};
use ornis_configuration::Configuration;
use ornis_schedule::QuietTime;
use std::sync::Arc;
use std::time::SystemTime;

/// The watch of the address in its thread, and what follows it.
pub struct RunningNetwork {
    watch: Background,
    restarts: Restarts,
    hour: HourOfDay,
}

impl RunningNetwork {
    /// The network of `configuration`, when it has an address and the office door.
    ///
    /// The names that a person adds by hand are watched with `assistant`.
    pub fn start(
        configuration: &Configuration,
        parts: &Parts,
        domain: Option<&OwnDomain>,
        assistant: Option<NamesAssistant>,
    ) -> Option<Self> {
        let office = parts.office.clone()?;
        Some(Self {
            watch: watch(configuration, parts, domain, assistant)?,
            restarts: Restarts::new(office, parts.randomness.clone()),
            hour: configuration.quiet_hour,
        })
    }

    /// End its watch, and wait for it.
    pub fn end(self) {
        self.watch.end();
    }

    /// Change the notices of `state` with what was found, and let each service take its new certificate.
    pub fn follow(&self, state: &mut State, now: SystemTime, zone: &Zone) {
        let quiet = QuietTime { hour: self.hour, zone };
        let renewed = self.watch.apply(&mut state.board, now);
        self.restarts.follow(&renewed, state, now, quiet);
    }
}

/// The watch of the address of `configuration`, with a domain or without one.
fn watch(
    configuration: &Configuration,
    parts: &Parts,
    own: Option<&OwnDomain>,
    assistant: Option<NamesAssistant>,
) -> Option<Background> {
    let (office, doors) = (parts.office.clone()?, parts.network.clone()?);
    let (clock, randomness) = (parts.clock.clone(), parts.randomness.clone());
    // Without a thread nothing of the network is watched; the services go on.
    if let Some(address) = Address::of_domain(configuration) {
        let own = own?;
        let watch = DomainWatch::new((address, own.address.clone()?), office, doors.ports, clock, randomness);
        let watch = match own.certificates() {
            Some(public) => watch.with_public(public),
            None => watch.with_told(own.told()),
        };
        return start(watch).ok();
    }
    let address = Address::of(configuration)?;
    let monotonic = parts.monotonic.clone();
    let watch = NetworkWatch::new(address, office, doors, clock, monotonic, randomness);
    let watch = match assistant {
        Some(assistant) => watch.with(assistant),
        None => watch,
    };
    let watch = match Guide::new(&parts.console.files.stylesheet()) {
        Ok(guide) => watch.guided_by(Arc::new(guide)),
        Err(_) => watch,
    };
    start(watch).ok()
}

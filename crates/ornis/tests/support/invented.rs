//! An invented computer with an installation that other devices use: its adapters, its ports, its network, and the other ends of
//! the local calls.
#![allow(
    dead_code,
    clippy::expect_used,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use crate::callers::{Heard, OWN, address_of, helper, installation, now, root_of, updater};
use ornis::network::names::Follower;
use ornis::network::{NetworkDoors, NetworkWatch};
use ornis::office::Office;
use ornis::service_watch::Services;
use ornis_clock::ManualClock;
use ornis_module::Layout;
use ornis_names::{
    InstallationName, Interface, InterfaceKind, Publication, Publisher, ServiceName, SimulatedInterfaces,
    SimulatedNetwork,
};
use ornis_ports::SimulatedPorts;
use ornis_random::CountingRandomness;
use ornis_services::SimulatedServices;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::Arc;

/// An invented computer with an installation that other devices use.
pub struct Invented {
    pub clock: ManualClock,
    pub network: SimulatedNetwork,
    pub interfaces: SimulatedInterfaces,
    pub ports: SimulatedPorts,
    pub updater: Arc<Heard>,
    pub helper: Arc<Heard>,
}

/// The five names on the network with `address`.
pub const fn all_at(address: Ipv4Addr) -> Publication {
    Publication::On {
        address,
        published: 5,
        taken: Vec::new(),
    }
}

pub fn adapter(address: IpAddr) -> Interface {
    Interface {
        name: "eth0".into(),
        index: 2,
        kind: InterfaceKind::Physical,
        addresses: vec![address],
        way_out: Some(100),
    }
}

impl Invented {
    pub fn new() -> Self {
        let clock = ManualClock::at(now());
        let interfaces = SimulatedInterfaces::default();
        interfaces.set(vec![adapter(OWN.into())]);
        Self {
            network: SimulatedNetwork::default(),
            ports: SimulatedPorts::default(),
            updater: updater(&clock),
            helper: helper(&root_of(&installation())),
            interfaces,
            clock,
        }
    }

    pub fn doors(&self) -> NetworkDoors {
        let network = self.network.clone();
        let publisher = move |installation: &InstallationName| {
            Publisher::new(installation, Box::new(network.clone()), Box::new(network.clone()))
        };
        NetworkDoors {
            issuing: self.helper.clone(),
            interfaces: Arc::new(self.interfaces.clone()),
            publisher: Arc::new(publisher),
            has_own_responder: Arc::new(|| true),
            ports: Arc::new(self.ports.clone()),
            trusted: Arc::new(ornis_certificates::KnownRoots::default()),
            root: (Ipv4Addr::LOCALHOST, 0).into(),
        }
    }

    pub fn office(&self) -> Office {
        let services = Services {
            layout: Layout::linux(Path::new("/absent")),
            manager: Arc::new(SimulatedServices::default()),
        };
        Office {
            services,
            updater: self.updater.clone(),
        }
    }

    pub fn watch(&self, configuration: &str) -> NetworkWatch {
        NetworkWatch::new(
            address_of(configuration).expect("an address"),
            self.office(),
            self.doors(),
            Arc::new(self.clock.clone()),
            Arc::new(self.clock.clone()),
            Arc::new(CountingRandomness::starting_at(0)),
        )
    }

    pub fn follower(&self) -> Follower {
        Follower::new(
            Arc::new(self.interfaces.clone()),
            (self.doors().publisher)(&installation()),
            Arc::new(self.clock.clone()),
        )
    }

    pub fn heard(&self) -> Vec<IpAddr> {
        let mut heard: Vec<IpAddr> = ServiceName::all(&installation())
            .iter()
            .flat_map(|name| self.network.heard(&name.host()))
            .collect();
        heard.dedup();
        heard
    }
}

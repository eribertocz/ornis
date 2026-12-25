//! The way to the public authority: only the host of the configuration, through the one door of the outbound connections
//! (CFG-3, row 3; ENG-1.14).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::domain::AuthorityWay;
use ornis_acme::{AcmeAuthority, AcmeClient, AcmeError, NoAnswer, Request, Transport};
use ornis_clock::{ManualClock, SystemMonotonic};
use ornis_configuration::{Configuration, HttpsAddress};
use ornis_outbound::{Endpoint, List, NetworkFault, OtherHosts, Outbound, SimulatedNetwork, system_tls};
use std::sync::Arc;
use std::time::SystemTime;

fn way(network: &SimulatedNetwork, configuration: &Configuration) -> AuthorityWay {
    let other = OtherHosts {
        acme_authority: vec![Endpoint::of(&configuration.address.acme_directory)],
        ..OtherHosts::default()
    };
    let list = List::new(configuration, other);
    let tls = system_tls().expect("the roots of the system");
    let network = Box::new(network.clone());
    let door = Outbound::over(
        configuration,
        list,
        tls.clone(),
        network,
        Arc::new(SystemMonotonic::new()),
    );
    AuthorityWay::over(Arc::new(door), tls)
}

#[test]
fn cfg_3_4_net_3_9_only_the_host_of_the_directory_is_reached() {
    let configuration = "[address]\nacme_directory = \"https://authority.example:14000/dir\"\n";
    let configuration = Configuration::parse(configuration.as_bytes()).expect("a configuration");
    let network = SimulatedNetwork::default();
    let way = way(&network, &configuration);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let runtime = runtime.expect("a runtime");
    let ask = |address: &str| {
        let address = HttpsAddress::parse(address).expect("an address");
        runtime.block_on(way.exchange(&address, Request::default()))
    };
    for other in ["https://other.example/dir", "https://authority.example/dir"] {
        assert_eq!(ask(other), Err(NoAnswer), "{other}");
    }
    assert!(network.resolved().is_empty() && network.opened().is_empty());
    network.faults([Some(NetworkFault::Refuse)]);
    assert_eq!(ask("https://authority.example:14000/dir"), Err(NoAnswer));
    assert_eq!(network.resolved(), ["authority.example"]);
}

#[test]
fn net_3_9_an_authority_that_nobody_reaches_is_told_as_one() {
    let configuration = Configuration::parse(b"").expect("a configuration");
    let network = SimulatedNetwork::default();
    network.faults([Some(NetworkFault::Refuse)]);
    let directory = configuration.address.acme_directory.clone();
    assert_eq!(directory.as_str(), "https://acme-v02.api.letsencrypt.org/directory");
    let clock = Arc::new(ManualClock::at(SystemTime::UNIX_EPOCH));
    let client = AcmeClient::new(directory, Arc::new(way(&network, &configuration)), clock);
    assert_eq!(client.terms(), Err(AcmeError::Unreachable));
}

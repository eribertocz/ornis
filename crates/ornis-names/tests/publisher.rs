//! The names follow the computer (NET-2.1, NET-2.2, NET-2.8). One suite passes on a network in memory and on
//! a real one, where a second computer asks.
#![allow(clippy::expect_used, reason = "tests: a failed expectation is a failed test")]

use ornis_names::{
    InstallationName, NetworkQuestion, OwnAddress, Publication, Publisher, ServiceName, SimulatedNetwork,
    StartResponder, TakenName,
};
use std::any::Any;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

#[cfg(target_os = "linux")]
#[path = "../../../tests/network/computers.rs"]
mod computers;

/// The addresses of the computer of the installation and of another device.
const OWN: Ipv4Addr = Ipv4Addr::new(10, 98, 0, 2);
const OTHER: Ipv4Addr = Ipv4Addr::new(10, 98, 0, 1);

/// The start of the clock.
const START: Duration = Duration::ZERO;

fn installation() -> InstallationName {
    InstallationName::parse("tejidos").expect("a name")
}

/// The five names on the network with `address`.
const fn all_at(address: Ipv4Addr) -> Publication {
    Publication::On {
        address,
        published: 5,
        taken: Vec::new(),
    }
}

/// The network of the suite, as another device sees it.
trait Network: Sync {
    fn own(&self) -> OwnAddress;
    fn start(&self) -> Box<dyn StartResponder>;
    fn question(&self) -> Box<dyn NetworkQuestion>;
    /// The address that the other device hears for `host`.
    fn heard(&self, host: &str) -> Option<IpAddr>;
    /// The other device answers `host` while the result is kept.
    fn other_answers(&self, host: &str) -> Box<dyn Any>;
}

fn conforms(network: &dyn Network) {
    let own = network.own();
    let names = ServiceName::all(&installation());
    let mut publisher = Publisher::new(&installation(), network.start(), network.question());
    assert_eq!(publisher.publication(), &Publication::Waiting);
    let published = all_at(own.address);
    let hears = |expected: Option<Ipv4Addr>| {
        let heard = std::thread::scope(|scope| {
            let ask = |name: &ServiceName| {
                let host = name.host();
                scope.spawn(move || network.heard(&host))
            };
            names.each_ref().map(ask).map(|asked| asked.join().expect("asked"))
        });
        assert_eq!(heard, [expected.map(IpAddr::V4); 5]);
    };

    publisher.follow(Some(own), false, START);
    assert_eq!(publisher.publication(), &published);
    hears(Some(own.address));
    assert_eq!(
        network.heard("another-tejidos.local"),
        None,
        "no other name is answered"
    );
    publisher.check(START);
    assert_eq!(publisher.publication(), &published);
    publisher.follow(Some(own), true, START);
    assert_eq!(publisher.publication(), &published, "again, after waking up");
    hears(Some(own.address));

    publisher.follow(None, false, START);
    assert_eq!(publisher.publication(), &Publication::NoAddress);
    hears(None);

    // NET-2.2: the name of another device is never taken nor changed, and only it is withdrawn.
    let taken = names.last().expect("a name");
    let other = network.other_answers(&taken.host());
    publisher.follow(Some(own), false, START);
    let one_taken = Publication::On {
        address: own.address,
        published: 4,
        taken: vec![TakenName {
            name: taken.clone(),
            address: Some(OTHER.into()),
        }],
    };
    assert_eq!(publisher.publication(), &one_taken);
    assert_eq!(network.heard(&taken.host()), Some(OTHER.into()));
    assert_eq!(
        network.heard(&names.first().expect("a name").host()),
        Some(own.address.into())
    );
    publisher.follow(Some(own), false, START);
    assert_eq!(publisher.publication(), &one_taken, "tried again, and still taken");
    drop(other);
    publisher.follow(Some(own), false, START);
    assert_eq!(
        publisher.publication(),
        &published,
        "without a person, once the name is free"
    );
    drop(publisher);
    hears(None);
}

impl Network for SimulatedNetwork {
    fn own(&self) -> OwnAddress {
        OwnAddress { address: OWN, index: 2 }
    }

    fn start(&self) -> Box<dyn StartResponder> {
        Box::new(self.clone())
    }

    fn question(&self) -> Box<dyn NetworkQuestion> {
        Box::new(self.clone())
    }

    fn heard(&self, host: &str) -> Option<IpAddr> {
        Self::heard(self, host).first().copied()
    }

    fn other_answers(&self, host: &str) -> Box<dyn Any> {
        Box::new(self.answer(host, OTHER.into()))
    }
}

#[test]
fn net_2_1_the_names_conform_in_memory() {
    conforms(&SimulatedNetwork::default());
}

fn publisher(network: &SimulatedNetwork) -> Publisher {
    Publisher::new(&installation(), Box::new(network.clone()), Box::new(network.clone()))
}

fn at(last: u8) -> OwnAddress {
    OwnAddress {
        address: Ipv4Addr::new(10, 98, 0, last),
        index: 2,
    }
}

#[test]
fn net_2_8_the_names_follow_the_address() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    let host = ServiceName::all(&installation()).first().expect("a name").host();
    for last in [2, 7, 2] {
        publisher.follow(Some(at(last)), false, START);
        assert_eq!(publisher.publication(), &all_at(at(last).address));
        assert_eq!(
            network.heard(&host),
            [IpAddr::V4(at(last).address)],
            "only the new address"
        );
    }
}

#[test]
fn net_2_8_names_that_were_lost_are_published_again() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    publisher.follow(Some(at(2)), false, START);
    network.forget();
    publisher.check(START);
    assert_eq!(publisher.publication(), &all_at(at(2).address));
    for name in ServiceName::all(&installation()) {
        assert_eq!(network.heard(&name.host()), [IpAddr::V4(at(2).address)]);
    }
    network.set_failing(true);
    publisher.follow(Some(at(3)), false, START);
    let nothing = Publication::On {
        address: at(3).address,
        published: 0,
        taken: Vec::new(),
    };
    assert_eq!(publisher.publication(), &nothing);
    network.set_failing(false);
    publisher.follow(Some(at(3)), false, START);
    assert_eq!(publisher.publication(), &all_at(at(3).address));
}

#[test]
fn net_2_8_a_question_that_could_not_be_asked_changes_nothing() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    publisher.follow(Some(at(2)), false, START);
    // Whoever published them again would answer them once more.
    network.forget();
    network.set_deaf(true);
    publisher.check(START);
    assert_eq!(publisher.publication(), &all_at(at(2).address));
    let host = ServiceName::all(&installation()).first().expect("a name").host();
    assert!(network.heard(&host).is_empty(), "it was not published again");
    network.set_deaf(false);
    publisher.check(START);
    assert_eq!(network.heard(&host), [IpAddr::V4(at(2).address)], "nobody answered");
}

#[test]
fn net_2_2_a_device_that_takes_a_name_later_is_found() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    publisher.follow(Some(at(2)), false, START);
    let name = ServiceName::all(&installation()).first().expect("a name").clone();
    let _other = network.answer(&name.host(), OTHER.into());
    publisher.check(START);
    let taken = TakenName {
        name: name.clone(),
        address: Some(OTHER.into()),
    };
    let one_taken = Publication::On {
        address: at(2).address,
        published: 4,
        taken: vec![taken],
    };
    assert_eq!(publisher.publication(), &one_taken);
    assert_eq!(network.heard(&name.host()), [IpAddr::V4(OTHER)]);
    let another = ServiceName::all(&installation()).last().expect("a name").host();
    assert_eq!(network.heard(&another), [IpAddr::V4(at(2).address)]);
}

#[test]
fn net_2_2_an_address_that_this_computer_lost_is_of_another_device_after_120_seconds() {
    let network = SimulatedNetwork::default();
    let mut publisher = publisher(&network);
    publisher.follow(Some(at(2)), false, START);
    let moved = Duration::from_secs(1000);
    publisher.follow(Some(at(7)), false, moved);
    // The router gave the old address to another device, which answers one of the names with it.
    let name = ServiceName::all(&installation()).first().expect("a name").clone();
    let _other = network.answer(&name.host(), at(2).address.into());
    publisher.follow(Some(at(7)), false, moved + Duration::from_secs(119));
    publisher.check(moved + Duration::from_secs(119));
    assert_eq!(
        publisher.publication(),
        &all_at(at(7).address),
        "a memory of the network"
    );
    publisher.follow(Some(at(7)), false, moved + Duration::from_secs(120));
    publisher.check(moved + Duration::from_secs(120));
    let taken = TakenName {
        name,
        address: Some(at(2).address.into()),
    };
    let one_taken = Publication::On {
        address: at(7).address,
        published: 4,
        taken: vec![taken],
    };
    assert_eq!(publisher.publication(), &one_taken);
}

#[cfg(target_os = "linux")]
#[path = "publisher/real.rs"]
mod real;

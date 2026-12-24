//! The address that the names give (NET-2.8, NET-5.1).
#![allow(clippy::expect_used, reason = "tests: a failed expectation is a failed test")]

use ornis_names::{Interface, InterfaceKind, Interfaces, SystemInterfaces, own_address, public_address};

fn interface(name: &str, index: u32, kind: InterfaceKind, addresses: &[&str], way_out: Option<u32>) -> Interface {
    Interface {
        name: name.to_owned(),
        index,
        kind,
        addresses: addresses.iter().map(|text| text.parse().expect("an address")).collect(),
        way_out,
    }
}

/// The address chosen among `interfaces`, in any order of them.
fn chosen(interfaces: &[Interface]) -> Option<String> {
    let mut turned = interfaces.to_vec();
    let first = own_address(interfaces);
    for _ in interfaces {
        turned.rotate_left(1);
        assert_eq!(own_address(&turned), first, "the order of the list changes nothing");
    }
    first.map(|own| own.address.to_string())
}

#[test]
fn net_2_8_a_virtual_adapter_and_a_vpn_are_never_published() {
    use InterfaceKind::{Loopback, Physical, Tunnel, Virtual};
    let itself = interface("lo", 1, Loopback, &["127.0.0.1", "::1"], None);
    let radio = interface("wlan0", 3, Physical, &["fe80::1", "192.168.1.20"], Some(600));
    let cable = interface("eth0", 2, Physical, &["192.168.7.20"], Some(100));
    let containers = interface("docker0", 4, Virtual, &["172.17.0.1"], None);
    // The VPN takes the whole traffic: its way out is the nearest one.
    let vpn = interface("tun0", 5, Tunnel, &["10.8.0.2"], Some(0));
    let every = [itself.clone(), radio.clone(), cable, containers.clone(), vpn.clone()];
    assert_eq!(chosen(&every).as_deref(), Some("192.168.7.20"));
    let without_cable = [itself.clone(), radio, containers.clone(), vpn.clone()];
    assert_eq!(chosen(&without_cable).as_deref(), Some("192.168.1.20"));
    assert_eq!(chosen(&[itself.clone(), containers.clone(), vpn.clone()]), None);

    // A network that is joined to no other still has names.
    let closed = interface("eth1", 6, Physical, &["10.0.0.4"], None);
    assert_eq!(
        chosen(&[itself.clone(), closed, containers, vpn]).as_deref(),
        Some("10.0.0.4")
    );
    // The bridge that took the place of the device is the way to the other devices.
    let device = interface("eth0", 2, Physical, &[], None);
    let bridge = interface("br0", 7, Virtual, &["192.168.7.21"], Some(425));
    assert_eq!(chosen(&[itself, device, bridge]).as_deref(), Some("192.168.7.21"));
}

#[test]
fn net_2_8_an_address_that_nobody_gave_is_none() {
    let alone = interface(
        "eth0",
        2,
        InterfaceKind::Physical,
        &["169.254.10.1", "fe80::1"],
        Some(1),
    );
    assert_eq!(chosen(&[alone]), None);
    assert_eq!(chosen(&[]), None);
    let both = interface(
        "eth0",
        2,
        InterfaceKind::Physical,
        &["198.51.100.2", "10.0.0.4"],
        Some(1),
    );
    assert_eq!(
        chosen(&[both]).as_deref(),
        Some("10.0.0.4"),
        "that of the internal network"
    );
}

#[test]
fn net_5_1_a_public_address_of_ipv6_is_found() {
    let of = |addresses: &[&str], kind| {
        let found = public_address(&[interface("eth0", 2, kind, addresses, Some(1))]);
        found.map(|address| address.to_string())
    };
    let device = InterfaceKind::Physical;
    assert_eq!(
        of(&["192.168.1.2", "fe80::1", "fd00::1", "2001:db8::7"], device).as_deref(),
        Some("2001:db8::7")
    );
    assert_eq!(of(&["fe80::1", "fd00::1", "::1"], device), None);
    assert_eq!(of(&["2001:db8::7"], InterfaceKind::Tunnel), None);
}

#[test]
fn net_2_8_the_adapters_of_this_computer_are_listed() {
    let interfaces = SystemInterfaces.list().expect("listed");
    let of_itself = |interface: &&Interface| interface.kind != InterfaceKind::Loopback;
    for interface in interfaces.iter().filter(of_itself) {
        assert!(
            interface.addresses.iter().all(|address| !address.is_loopback()),
            "{interface:?}"
        );
    }
    if let Some(own) = own_address(&interfaces) {
        assert!(
            std::net::UdpSocket::bind((own.address, 0)).is_ok(),
            "{own:?} is of this computer"
        );
    }
}

//! The network adapters of this computer, and which of their addresses the names give (NET-2.8): that of the
//! adapter that reaches the other devices, never that of a virtual one or of a VPN.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex, PoisonError};

/// What an adapter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterfaceKind {
    /// A device of the computer, by cable or by radio.
    Physical,
    /// One that a program made: of virtual machines, of containers, or a bridge.
    Virtual,
    /// A tunnel: a VPN.
    Tunnel,
    /// The computer itself.
    Loopback,
}

/// One adapter that is connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    /// Its name.
    pub name: String,
    /// Its number in the system.
    pub index: u32,
    /// What it is.
    pub kind: InterfaceKind,
    /// Its addresses.
    pub addresses: Vec<IpAddr>,
    /// How far the way to other networks through it is, when it has one: the least is used.
    pub way_out: Option<u32>,
}

/// The address that the names give, and the adapter that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnAddress {
    /// The address.
    pub address: Ipv4Addr,
    /// The number of the adapter.
    pub index: u32,
}

/// The address of `interface` that other devices can use, one of an internal network first. One that the computer
/// gave itself because nobody gave it any reaches no one.
fn usable(interface: &Interface) -> Option<Ipv4Addr> {
    let fourths = interface.addresses.iter().filter_map(|address| match address {
        IpAddr::V4(address) => Some(*address),
        IpAddr::V6(_) => None,
    });
    let reach = |address: &Ipv4Addr| !address.is_loopback() && !address.is_link_local() && !address.is_unspecified();
    // The first of those that are least far.
    fourths.filter(reach).min_by_key(|address| !address.is_private())
}

/// The address that the names give (NET-2.8): that of a device with a way out, or else of a device without
/// one, as in a network that is not joined to any other. A virtual adapter counts only when it is itself the
/// way out: the bridge of a computer whose device has no address of its own.
pub fn own_address(interfaces: &[Interface]) -> Option<OwnAddress> {
    let order = |interface: &&Interface| {
        let rank = match (interface.kind, interface.way_out) {
            (InterfaceKind::Physical, Some(_)) => 0,
            (InterfaceKind::Physical, None) => 1,
            _ => 2,
        };
        (rank, interface.way_out.unwrap_or(u32::MAX), interface.index)
    };
    let is_right = |interface: &&Interface| match interface.kind {
        InterfaceKind::Physical => true,
        InterfaceKind::Virtual => interface.way_out.is_some(),
        InterfaceKind::Tunnel | InterfaceKind::Loopback => false,
    };
    let with_address = interfaces.iter().filter(|interface| usable(interface).is_some());
    let chosen = with_address.filter(is_right).min_by_key(order)?;
    Some(OwnAddress {
        address: usable(chosen)?,
        index: chosen.index,
    })
}

/// The first public address of IPv6 of an adapter that is no tunnel (NET-5.1).
pub fn public_address(interfaces: &[Interface]) -> Option<Ipv6Addr> {
    let own = interfaces
        .iter()
        .filter(|interface| interface.kind != InterfaceKind::Tunnel);
    own.flat_map(|interface| &interface.addresses)
        .find_map(|address| match address {
            // The addresses of the internet are those of 2000::/3 (RFC 4291).
            IpAddr::V6(address) if address.segments()[0] & 0xE000 == 0x2000 => Some(*address),
            _ => None,
        })
}

/// What lists the adapters of a computer.
pub trait Interfaces: Send + Sync {
    /// Every adapter that is connected.
    fn list(&self) -> io::Result<Vec<Interface>>;
}

/// The adapters of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemInterfaces;

impl Interfaces for SystemInterfaces {
    fn list(&self) -> io::Result<Vec<Interface>> {
        #[cfg(target_os = "linux")]
        return crate::linux_interfaces::list();
        #[cfg(windows)]
        {
            use ornis_windows::AdapterKind;
            let interface = |adapter: ornis_windows::Adapter| Interface {
                name: adapter.name,
                index: adapter.index,
                kind: match adapter.kind {
                    AdapterKind::Physical => InterfaceKind::Physical,
                    AdapterKind::Virtual => InterfaceKind::Virtual,
                    AdapterKind::Tunnel => InterfaceKind::Tunnel,
                    AdapterKind::Loopback => InterfaceKind::Loopback,
                },
                addresses: adapter.addresses,
                way_out: adapter.way_out,
            };
            Ok(ornis_windows::adapters()?.into_iter().map(interface).collect())
        }
        // Without the office door (INS-1.7), the route of the system is enough.
        #[cfg(not(any(target_os = "linux", windows)))]
        Ok(vec![Interface {
            name: String::new(),
            index: 0,
            kind: InterfaceKind::Physical,
            addresses: crate::local_addresses(),
            way_out: Some(0),
        }])
    }
}

/// The adapters of a computer in memory, for tests. Their copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedInterfaces(Arc<Mutex<Vec<Interface>>>);

impl SimulatedInterfaces {
    /// Let the computer have these adapters.
    pub fn set(&self, interfaces: Vec<Interface>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = interfaces;
    }
}

impl Interfaces for SimulatedInterfaces {
    fn list(&self) -> io::Result<Vec<Interface>> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }
}

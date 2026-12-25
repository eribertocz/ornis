//! The address of this computer on the local network, by the route of the system.

use crate::NAMES_PORT;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

/// The address this computer would use toward `probe`. A UDP socket only chooses its route when
/// connected: no packet is sent.
fn route_address(bind: IpAddr, probe: SocketAddr) -> Option<IpAddr> {
    let socket = UdpSocket::bind(SocketAddr::new(bind, 0)).ok()?;
    socket.connect(probe).ok()?;
    let address = socket.local_addr().ok()?.ip();
    (!address.is_unspecified() && !address.is_loopback()).then_some(address)
}

/// The address of this computer on the local network: the IPv4 address of its default route,
/// the one address the test client and the candidate listen on.
pub fn local_addresses() -> Vec<IpAddr> {
    let probe = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), 9);
    route_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED), probe)
        .into_iter()
        .collect()
}

/// The first address of IPv4 that this computer finds for `host`, as any of its programs does, or `None` when
/// it finds none. Nothing is sent to that address.
pub fn resolved(host: &str) -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((host, NAMES_PORT)).ok()?;
    Some(socket.peer_addr().ok()?.ip())
}

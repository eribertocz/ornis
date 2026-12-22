//! Step 3, the names (PRT-4.2): `<installation>.local` and `<installation>-id.local`, through the
//! responder of the system first, the own one where none runs and on Windows.

use ornis_names::{InstallationName, NamesError, Registrations, Responder, Service, ServiceName, register_names};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

/// The two names of the test: the test client's and the candidate's (PRT-4.1).
pub fn test_names(installation: &InstallationName) -> [ServiceName; 2] {
    [
        ServiceName::new(installation, Service::Ceyx),
        ServiceName::new(installation, Service::BundledProvider),
    ]
}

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

/// Register the two names of the test for `addresses` through `responder`.
pub fn publish_names(
    responder: &dyn Responder,
    installation: &InstallationName,
    addresses: &[IpAddr],
) -> Result<Registrations, NamesError> {
    register_names(responder, &test_names(installation), addresses)
}

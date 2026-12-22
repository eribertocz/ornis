//! Step 3, the names (PRT-4.2, PRT-4.4): `<installation>.local` and `<installation>-id.local`, through the
//! responder of the system first, the own one where none runs and on Windows.

use crate::catalog::{Key, Message};
use crate::name_question::{NameQuestion, Proof};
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

/// The text of a name `device` answers in place of this computer.
fn taken(name: &ServiceName, device: IpAddr) -> Message {
    Message::new(Key::NameTaken)
        .with("name", name.host())
        .with("address", device.to_string())
}

/// The text of a name that was not registered, when another device answers it. A responder that
/// does not tell the address of that device leaves it to the question from `address`.
pub fn refused_name(error: &NamesError, question: &dyn NameQuestion, address: IpAddr) -> Option<Message> {
    let NamesError::NameTaken { name, address: device } = error else {
        return None;
    };
    let device = device.or_else(|| match question.prove(&name.host(), address) {
        Proof::Taken(device) => Some(device),
        Proof::Answered | Proof::Silent => None,
    })?;
    Some(taken(name, device))
}

/// Ask for each name of `installation` as another device would, from `address`; the text of the
/// first that does not answer with it (PRT-4.4).
pub fn unproved_name(question: &dyn NameQuestion, installation: &InstallationName, address: IpAddr) -> Option<Message> {
    test_names(installation)
        .iter()
        .find_map(|name| match question.prove(&name.host(), address) {
            Proof::Answered => None,
            Proof::Silent => Some(Message::new(Key::NameSilent).with("name", name.host())),
            Proof::Taken(device) => Some(taken(name, device)),
        })
}

//! The DNS client of Windows, the system responder of Windows (NET-2.1, TEC-3).

use crate::{Operation, RegisterFailure, Registration, Responder, ResponderError, ResponderKind, ServiceName};
use ornis_windows::ServiceRegistration;
use std::net::IpAddr;

/// The service type each name is registered with: the services serve HTTPS (NET-4.2).
const SERVICE_TYPE: &str = "_https._tcp.local";
/// The port of the service registered with each name (NET-4.2).
const SERVICE_PORT: u16 = 443;

/// The DNS client of Windows.
#[derive(Debug, Default)]
pub struct WindowsResponder;

/// A failure of the DNS client.
const fn error(operation: Operation) -> ResponderError {
    ResponderError::new(ResponderKind::WindowsDnsClient, operation)
}

impl Responder for WindowsResponder {
    fn kind(&self) -> ResponderKind {
        ResponderKind::WindowsDnsClient
    }

    fn answering_address(&self, name: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        ornis_windows::query_multicast_address(&name.host()).map_err(|_| error(Operation::Query))
    }

    fn register(&self, name: &ServiceName, addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        let ipv4 = addresses.iter().find_map(|address| match address {
            IpAddr::V4(address) => Some(*address),
            IpAddr::V6(_) => None,
        });
        let ipv6 = addresses.iter().find_map(|address| match address {
            IpAddr::V6(address) => Some(*address),
            IpAddr::V4(_) => None,
        });
        let instance = format!("{}.{SERVICE_TYPE}", name.label());
        ornis_windows::register_service(&instance, &name.host(), ipv4, ipv6, SERVICE_PORT)
            .map(|registration| Box::new(WindowsRegistration(registration)) as Box<dyn Registration>)
            .map_err(|_| RegisterFailure::Responder(error(Operation::Register)))
    }
}

/// A name kept by the DNS client.
struct WindowsRegistration(#[expect(dead_code, reason = "kept only to be dropped")] ServiceRegistration);

impl Registration for WindowsRegistration {}

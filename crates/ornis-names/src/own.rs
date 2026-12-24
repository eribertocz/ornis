//! The own responder, `mdns-sd`, used where no system responder runs, and on Windows (NET-2.1, TEC-2).

use crate::{
    NetworkQuestion, Operation, OwnAddress, RegisterFailure, Registration, Responder, ResponderError, ResponderKind,
    ServiceName,
};
use mdns_sd::{DaemonEvent, HostnameResolutionEvent, IfKind, ServiceDaemon, ServiceInfo};
use ornis_clock::Deadline;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// How long a query waits for a device to answer a name.
const QUERY_TIMEOUT: Duration = Duration::from_secs(3);
/// How long a registration waits for the probing of RFC 6762 to find a conflict.
const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
/// The service type each name is announced with: the services serve HTTPS (NET-4.2).
const SERVICE_TYPE: &str = "_https._tcp.local.";
/// The port of the service announced with each name (NET-4.2).
const SERVICE_PORT: u16 = 443;

/// The own responder of `ornis`.
pub struct OwnResponder {
    daemon: ServiceDaemon,
}

impl OwnResponder {
    /// Start the own responder.
    pub fn start() -> Result<Self, ResponderError> {
        let daemon = ServiceDaemon::new().map_err(|_| error(Operation::Start))?;
        Ok(Self { daemon })
    }

    /// Start the own responder on the adapter with `address` alone: it hears no question of any other
    /// network, and answers none (NET-2.8).
    pub fn on(address: Ipv4Addr) -> Result<Self, ResponderError> {
        let responder = Self::start()?;
        let only = responder
            .daemon
            .disable_interface(IfKind::All)
            .and_then(|()| responder.daemon.enable_interface(IfKind::Addr(address.into())));
        only.map_err(|_| error(Operation::Start))?;
        Ok(responder)
    }
}

/// The question to the network from the port of the names itself, as the responders ask each other. The answers come
/// to every device, so that a firewall that refuses what this computer did not ask for lets them through where it lets
/// the questions of the others through (NET-2.2). It starts anew each time, and remembers nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct ResponderQuestion;

impl ResponderQuestion {
    /// How long the answers are heard.
    const LISTENS: Duration = Duration::from_secs(2);

    /// Every address that `responder` hears for `name`.
    fn heard(responder: &OwnResponder, name: &ServiceName) -> Vec<IpAddr> {
        let host = host(name);
        let mut heard: Vec<IpAddr> = Vec::new();
        let Ok(events) = responder.daemon.resolve_hostname(&host, None) else {
            return heard;
        };
        let deadline = Deadline::after(Self::LISTENS);
        while let Some(Ok(event)) = deadline.remaining().map(|left| events.recv_timeout(left)) {
            if let HostnameResolutionEvent::AddressesFound(_, found) = event {
                heard.extend(found.iter().map(mdns_sd::ScopedIp::to_ip_addr));
            }
        }
        let _stopped = responder.daemon.stop_resolve_hostname(&host);
        heard.sort_unstable();
        heard.dedup();
        heard
    }
}

impl NetworkQuestion for ResponderQuestion {
    fn ask(&self, own: OwnAddress, names: &[ServiceName]) -> Vec<Vec<IpAddr>> {
        let Ok(responder) = OwnResponder::on(own.address) else {
            return vec![Vec::new(); names.len()];
        };
        let responder = &responder;
        let heard = std::thread::scope(|scope| {
            let ask = |name| scope.spawn(move || Self::heard(responder, name));
            let asked: Vec<_> = names.iter().map(ask).collect();
            asked.into_iter().map(|one| one.join().unwrap_or_default()).collect()
        });
        responder.close();
        heard
    }
}

/// A failure of the own responder.
const fn error(operation: Operation) -> ResponderError {
    ResponderError::new(ResponderKind::Own, operation)
}

/// The host name of `name` as `mdns-sd` writes it, with the final dot.
fn host(name: &ServiceName) -> String {
    format!("{}.", name.host())
}

impl Responder for OwnResponder {
    fn kind(&self) -> ResponderKind {
        ResponderKind::Own
    }

    fn answering_address(&self, name: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        let host = host(name);
        let timeout = u64::try_from(QUERY_TIMEOUT.as_millis()).unwrap_or(u64::MAX);
        let events = self
            .daemon
            .resolve_hostname(&host, Some(timeout))
            .map_err(|_| error(Operation::Query))?;
        let mut answer = None;
        let deadline = Deadline::after(QUERY_TIMEOUT + PROBE_TIMEOUT);
        while let Some(Ok(event)) = deadline.remaining().map(|left| events.recv_timeout(left)) {
            match event {
                HostnameResolutionEvent::AddressesFound(_, found) => {
                    answer = found.iter().map(mdns_sd::ScopedIp::to_ip_addr).min();
                    break;
                }
                HostnameResolutionEvent::SearchTimeout(_) | HostnameResolutionEvent::SearchStopped(_) => break,
                _ => {}
            }
        }
        let _stopped = self.daemon.stop_resolve_hostname(&host);
        Ok(answer)
    }

    fn register(&self, name: &ServiceName, addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        let host = host(name);
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            name.label(),
            &host,
            addresses,
            SERVICE_PORT,
            HashMap::new(),
        )
        .map_err(|_| RegisterFailure::Responder(error(Operation::Register)))?;
        let fullname = info.get_fullname().to_owned();
        let events = self
            .daemon
            .monitor()
            .map_err(|_| RegisterFailure::Responder(error(Operation::Register)))?;
        self.daemon
            .register(info)
            .map_err(|_| RegisterFailure::Responder(error(Operation::Register)))?;
        let registration = OwnRegistration {
            daemon: self.daemon.clone(),
            fullname,
        };
        let deadline = Deadline::after(PROBE_TIMEOUT);
        while let Some(Ok(event)) = deadline.remaining().map(|left| events.recv_timeout(left)) {
            if let DaemonEvent::NameChange(change) = event
                && (change.original == host || change.original == registration.fullname)
            {
                return Err(RegisterFailure::Conflict);
            }
        }
        Ok(Box::new(registration))
    }

    fn close(&self) {
        let _stopped = self.daemon.shutdown();
    }
}

/// A name kept by the own responder.
struct OwnRegistration {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Registration for OwnRegistration {}

impl Drop for OwnRegistration {
    fn drop(&mut self) {
        let _unregistered = self.daemon.unregister(&self.fullname);
    }
}

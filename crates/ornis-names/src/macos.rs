//! mDNSResponder, the system responder of macOS (NET-2.1, TEC-3).

use crate::{Operation, RegisterFailure, Registration, Responder, ResponderError, ResponderKind, ServiceName};
use ornis_macos::{NameRegistration, RegisterOutcome};
use std::net::IpAddr;

/// mDNSResponder.
#[derive(Debug, Default)]
pub struct MacosResponder;

/// A failure of mDNSResponder.
const fn error(operation: Operation) -> ResponderError {
    ResponderError::new(ResponderKind::MdnsResponder, operation)
}

impl Responder for MacosResponder {
    fn kind(&self) -> ResponderKind {
        ResponderKind::MdnsResponder
    }

    fn answering_address(&self, name: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        ornis_macos::query_address(&name.host()).map_err(|_| error(Operation::Query))
    }

    fn register(&self, name: &ServiceName, addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        match ornis_macos::register_name(&name.host(), addresses) {
            Ok((RegisterOutcome::Registered, registration)) => Ok(Box::new(MacosRegistration(registration))),
            Ok((RegisterOutcome::Conflict, _)) => Err(RegisterFailure::Conflict),
            Err(_) => Err(RegisterFailure::Responder(error(Operation::Register))),
        }
    }
}

/// A name kept by mDNSResponder.
struct MacosRegistration(#[expect(dead_code, reason = "kept only to be dropped")] NameRegistration);

impl Registration for MacosRegistration {}

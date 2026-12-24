//! The names of an installation on the local network (NET-2.1, NET-2.2, NET-4.1, PRT-4.2): the
//! installation name, the internal name of each service, and their registration through the
//! mDNS responder of the system, or through the own one where none runs and on Windows (TEC-2).
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod avahi;
mod dns_message;
mod hosts;
mod installation;
#[cfg(target_os = "macos")]
mod macos;
mod name_question;
mod own;
mod registration;
mod responder;
mod route;
mod select;
mod service;

pub use dns_message::{address_question, answered_addresses};
pub use hosts::{
    HostsError, HostsFile, HostsGate, SimulatedHosts, SystemHosts, hosts_lines, with_names, without_lines,
};
pub use installation::{InstallationName, InstallationNameError, MAXIMUM_LENGTH, MINIMUM_LENGTH};
pub use name_question::{MulticastQuestion, NameQuestion, Proof};
pub use own::OwnResponder;
pub use registration::{NAME_TAKEN, NamesError, Registrations, register_names};
pub use responder::{Operation, RegisterFailure, Registration, Responder, ResponderError, ResponderKind};
pub use route::local_addresses;
pub use select::{choose_responder, local_responder, system_responder};
pub use service::{LOCAL_DOMAIN, NAMES_PORT, ROOT_PORT, Service, ServiceName};

//! The names of an installation on the local network (NET-2.1, NET-2.2, NET-4.1, PRT-4.2): the
//! installation name, the internal name of each service, and their registration through the
//! mDNS responder of the system, or through the own one only where none runs (TEC-2).
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod avahi;
mod installation;
#[cfg(target_os = "macos")]
mod macos;
mod own;
mod registration;
mod responder;
mod select;
mod service;
#[cfg(windows)]
mod windows;

pub use installation::{InstallationName, InstallationNameError, MAXIMUM_LENGTH, MINIMUM_LENGTH};
pub use own::OwnResponder;
pub use registration::{NAME_TAKEN, NamesError, Registrations, register_names};
pub use responder::{Operation, RegisterFailure, Registration, Responder, ResponderError, ResponderKind};
pub use select::{choose_responder, local_responder, system_responder};
pub use service::{LOCAL_DOMAIN, Service, ServiceName};

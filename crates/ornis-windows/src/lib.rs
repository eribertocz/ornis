//! The doors of Windows that have no safe wrapper (TEC-3), each behind a safe interface: the
//! registration of a name with the DNS client (NET-2.1), the service host and the services of the
//! Service Control Manager, job objects, explicit file permissions, the environment of a service
//! in the registry, the elevation of the process and the user interface language (PRT-2.6 to
//! PRT-2.9). On other systems it is empty.
#![deny(unsafe_code)]

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "the one module of this crate that calls the system interfaces of Windows (TEC-3)"
)]
mod system;

#[cfg(windows)]
pub use system::dns::{DnsError, ServiceRegistration, query_multicast_address, register_service};
#[cfg(windows)]
pub use system::elevation::is_elevated_administrator;
#[cfg(windows)]
pub use system::host::run_service_host;
#[cfg(windows)]
pub use system::job::Job;
#[cfg(windows)]
pub use system::language::user_interface_language;
#[cfg(windows)]
pub use system::permissions::{Access, Grant, protect};
#[cfg(windows)]
pub use system::registry::set_service_environment;
#[cfg(windows)]
pub use system::services::{install_service, remove_service, service_process, start_service};

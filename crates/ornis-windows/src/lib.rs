//! The doors of Windows that have no safe wrapper (TEC-3). This crate holds only the
//! registration of a name with the DNS client of Windows (NET-2.1), behind a safe interface.
//! On other systems it is empty.
#![deny(unsafe_code)]

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "the one module of this crate that calls the system interfaces of Windows (TEC-3)"
)]
mod system;

#[cfg(windows)]
pub use system::dns::{DnsError, ServiceRegistration, query_multicast_address, register_service};

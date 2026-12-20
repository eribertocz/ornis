//! The doors of macOS that have no safe wrapper (TEC-3). This crate holds only the registration
//! of a name with mDNSResponder (NET-2.1), behind a safe interface. On other systems it is empty.
#![deny(unsafe_code)]

#[cfg(target_os = "macos")]
#[allow(
    unsafe_code,
    reason = "the one module of this crate that calls the DNS-SD API of macOS (TEC-3)"
)]
mod dns_sd;

#[cfg(target_os = "macos")]
pub use dns_sd::{DnsServiceError, NameRegistration, RegisterOutcome, query_address, register_name};

//! The trust of this computer in the root of the local authority (NET-2.5): the store of the system and, on
//! Linux, the machine-wide policies of the browsers that do not read it. Nothing is written in the home of
//! a person.
//!
//! [`TrustStore`] is the door: `LinuxTrust`, `WindowsTrust`, and [`SimulatedTrust`] in memory. The caller
//! has already checked the root.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod browsers;
#[cfg(target_os = "linux")]
mod files;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod pem;
mod simulated;
mod store;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::LinuxTrust;
pub use simulated::{Gate, SimulatedTrust};
pub use store::{Fingerprint, Kept, Root, TrustError, TrustStore};
#[cfg(windows)]
pub use windows::WindowsTrust;

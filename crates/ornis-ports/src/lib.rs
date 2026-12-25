//! The ports of the installation: which program holds one (INS-5.1, INS-5.6), and whether this computer can
//! listen on it.
//!
//! [`Ports`] is the door: `LinuxPorts`, `WindowsPorts`, and [`SimulatedPorts`] in memory.
#![forbid(unsafe_code)]

mod free;
mod holder;
#[cfg(target_os = "linux")]
mod linux;
mod simulated;
#[cfg(windows)]
mod windows;

pub use free::is_free;
pub use holder::{Holder, Ports, PortsError, shown};
#[cfg(target_os = "linux")]
pub use linux::LinuxPorts;
pub use simulated::SimulatedPorts;
#[cfg(windows)]
pub use windows::WindowsPorts;

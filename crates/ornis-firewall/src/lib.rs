//! The firewall of the computer (NET-5.1, NET-5.2, PRC-7.8), and the category of the network of Windows
//! (INS-5.2), which `ornis` reads and never changes.
//!
//! [`HostFirewall`] is the door: [`LinuxFirewall`] with nftables, `ufw` and `firewalld`, `WindowsFirewall`,
//! and [`SimulatedFirewall`] in memory. What it is asked is a [`Policy`]: the ranges, already checked, and who
//! reaches each port of the installation. It says nothing of any other port.
#![forbid(unsafe_code)]

mod category;
#[cfg(target_os = "linux")]
mod chain;
#[cfg(target_os = "linux")]
mod firewalld;
mod host;
#[cfg(target_os = "linux")]
mod iptables;
#[cfg(target_os = "linux")]
mod linux;
mod netsh;
#[cfg(target_os = "linux")]
mod nftables;
#[cfg(target_os = "linux")]
mod others;
mod policy;
mod simulated;
mod system_programs;
#[cfg(target_os = "linux")]
mod tool;
#[cfg(target_os = "linux")]
mod ufw;
#[cfg(windows)]
mod windows;

pub use category::{NetworkCategory, ReadCategory, category_script, parse_category, system_network_category};
pub use host::{FirewallError, HostFirewall, Made};
#[cfg(target_os = "linux")]
pub use linux::LinuxFirewall;
pub use netsh::{Firewall, Netsh, Protocol, Rule, add_rule_arguments, delete_rule_arguments, system_firewall};
pub use policy::{Policy, Port, RANGE_PUBLIC, RangeRefused, Ranges, Reach, Transport};
pub use simulated::{Gate, SimulatedFirewall};
pub use system_programs::{NETSH, POWERSHELL, TASKKILL, system_program, system_program_in};
#[cfg(windows)]
pub use windows::WindowsFirewall;

//! The firewall of the computer (NET-5.1), and the category of the network of Windows (INS-5.2), which
//! `ornis` reads and never changes.
#![forbid(unsafe_code)]

mod category;
mod netsh;
mod system_programs;

pub use category::{NetworkCategory, ReadCategory, category_script, parse_category, system_network_category};
pub use netsh::{Firewall, Netsh, Protocol, Rule, add_rule_arguments, delete_rule_arguments, system_firewall};
pub use system_programs::{NETSH, POWERSHELL, TASKKILL, system_program, system_program_in};

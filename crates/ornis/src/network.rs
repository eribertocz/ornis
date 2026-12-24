//! The network of the installation in the office door (NET): its address, its names, the root certificate on
//! port 80, the leaves of the services and their ports.

pub mod address;
pub mod checks;
pub mod issuing_call;
pub mod leaves;
#[cfg(target_os = "linux")]
mod linux_disks;
pub mod names;
pub mod root_file;
mod watch;

pub use watch::{Background, Change, MakePublisher, NetworkDoors, NetworkWatch};

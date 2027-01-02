//! The network of the installation in the office door (NET): its address, its names, the root certificate with its guide on
//! port 80, the leaves of the services and their ports.

pub mod address;
mod assistant;
mod background;
pub mod checks;
pub mod guide;
pub mod issuing_call;
pub mod leaves;
#[cfg(target_os = "linux")]
mod linux_disks;
pub mod names;
pub mod names_line;
pub mod root_file;
mod root_request;
mod running;
mod watch;

pub use assistant::{NAMES_FILE, NamesAssistant};
pub use background::{Background, Change, Look, Renewed, Waker, start};
pub use running::RunningNetwork;
pub use watch::{MakePublisher, NetworkDoors, NetworkWatch};
pub(crate) use watch::{owners_of, ports_taken};

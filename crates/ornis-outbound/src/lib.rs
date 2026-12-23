//! The one door of the outbound connections of `ornis` (CFG-3, ENG-1.14).
//!
//! [`Outbound::open`] opens a connection only to a host of the list, and only while its row is
//! open. The network behind it is private to this crate, and the architecture test of the
//! workspace proves that no other crate opens a connection by itself (EXP-6.1).
#![forbid(unsafe_code)]

mod door;
mod list;
mod network;
mod proxy;

pub use door::{Opening, Outbound, OutboundError};
pub use list::{Destination, Endpoint, Kind, List, OtherHosts, Request};
pub use network::{Connecting, Network, NetworkFault, SimulatedNetwork, Stream, system_tls};
pub use proxy::proxy_accepts;

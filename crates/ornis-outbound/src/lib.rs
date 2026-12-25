//! The one door of the outbound connections of `ornis` (CFG-3, ENG-1.14).
//!
//! [`Outbound::open`] opens a connection only to a host of the list, and only while its row is
//! open. It also resolves the names, once for each connection (CFG-3.5). The network behind it is
//! private to this crate. The architecture test of the workspace looks in the code and in the
//! manifest of every other crate for the names and the libraries that open a connection (EXP-6.1).
//! It is a search, not a proof: it does not see what a program that `ornis` starts opens, nor what
//! a library that it does not know does.
#![forbid(unsafe_code)]

mod door;
mod exchange;
pub mod http;
mod list;
mod network;
mod proxy;

pub use door::{AddressCondition, Opening, Outbound, OutboundError};
pub use exchange::{Exchange, ExchangeError, Limits, secure};
pub use list::{Destination, Endpoint, Kind, List, OtherHosts, Request};
pub use network::{
    Connecting, Network, NetworkFault, Resolving, SIMULATED_ADDRESS, SimulatedNetwork, Stream, system_tls, tls_of_roots,
};
pub use proxy::proxy_accepts;

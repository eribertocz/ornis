//! What `start` and `stop` act on: the system, or invented stand-ins in tests.

use crate::download::Fetch;
use crate::firewall::Firewall;
use crate::name_question::NameQuestion;
use crate::network::ReadCategory;
use crate::pins::Pins;
use crate::randomness::Randomness;
use crate::service::ServiceManager;
use ornis_clock::Clock;
use ornis_names::{Responder, ResponderError};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Handle;

/// The ports the program serves and reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ports {
    /// The address the test client and the root pages listen on.
    pub listen: IpAddr,
    /// The port of the root pages, 80.
    pub http: u16,
    /// The port of the test client, 443 (NET-4.2).
    pub https: u16,
    /// The port of the candidate, 8443 (NET-4.2).
    pub candidate: u16,
}

impl Ports {
    /// The ports of PRT-2.3 and PRT-4.1, on every address of the computer.
    pub const SYSTEM: Self = Self {
        listen: IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED),
        http: 80,
        https: 443,
        candidate: crate::connection::CANDIDATE_PORT,
    };
}

/// The responder of the names, chosen when step 3 starts.
pub type ChooseResponder = Box<dyn Fn() -> Result<Box<dyn Responder>, ResponderError>>;

/// Everything `start` and `stop` act on.
pub struct Environment {
    /// The runtime of the connections and the servers.
    pub runtime: Handle,
    /// The pinned candidates.
    pub pins: Pins,
    /// The platform of DLV-2.2 of this program.
    pub platform: String,
    /// The clock (ENG-1.7).
    pub clock: Box<dyn Clock>,
    /// The randomness (ENG-1.7).
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The download of the candidate's file.
    pub fetch: Box<dyn Fetch>,
    /// The service manager.
    pub services: Box<dyn ServiceManager>,
    /// The responder of the names.
    pub responder: ChooseResponder,
    /// The addresses the names are published for.
    pub addresses: Vec<IpAddr>,
    /// The ports.
    pub ports: Ports,
    /// The pause between two readings of the candidate's readiness, and the longest wait.
    pub readiness: (Duration, Duration),
    /// The firewall to change, none where the system's is left unchanged (PRT-2.10).
    pub firewall: Option<Box<dyn Firewall>>,
    /// The question that proves the names (PRT-4.4).
    pub question: Box<dyn NameQuestion>,
    /// What reads the category of the network (PRT-2.12).
    pub network: ReadCategory,
}

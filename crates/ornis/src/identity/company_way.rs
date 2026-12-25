//! The way to a provider at the address that a person wrote (IDP-2.1), through the one door of the outbound
//! connections.

use super::provider_way::{answer, no_answer};
use ornis_configuration::HttpsAddress;
use ornis_identity::exchange::{Answer, AnyProvider, NoAnswer, Request};
use ornis_outbound::{Destination, Endpoint, Exchange, Limits, OtherHosts, Outbound, http};
use rustls::ClientConfig;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::runtime::Runtime;

/// The limits of IDP-2.1.
const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    body: 1 << 20,
};

/// Makes the door of this computer whose list has these hosts besides those of the configuration.
pub type MakeDoor = Box<dyn Fn(OtherHosts) -> Outbound + Send + Sync>;

/// A provider that is not the one of this computer.
pub struct ProviderElsewhere {
    door: MakeDoor,
    tls: Arc<ClientConfig>,
    runtime: Mutex<Runtime>,
}

impl ProviderElsewhere {
    /// Any provider that proves its name with `tls`, through the doors that `door` makes.
    pub fn new(door: MakeDoor, tls: Arc<ClientConfig>) -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        Ok(Self {
            door,
            tls,
            runtime: Mutex::new(runtime),
        })
    }
}

impl AnyProvider for ProviderElsewhere {
    fn exchange(
        &self,
        address: &HttpsAddress,
        condition: &(dyn Fn(IpAddr) -> bool + Sync),
        request: &Request,
    ) -> Result<Answer, NoAnswer> {
        let to = ornis_outbound::Request {
            destination: Destination::IdentityProvider,
            endpoint: Endpoint::of(address),
            action: None,
        };
        // Row 5 of the list is open for the host that is asked, and for no longer than this answer.
        let door = (self.door)(OtherHosts {
            identity_provider: vec![to.endpoint.clone()],
            ..OtherHosts::default()
        });
        let asked = Exchange {
            to: &to,
            condition: Some(condition),
            server: None,
            tls: &self.tls,
            limits: LIMITS,
        };
        let sent = http::Request {
            method: request.method.clone(),
            target: request.target.clone(),
            headers: request.headers.clone(),
            body: request.body.clone(),
        };
        let runtime = self.runtime.lock().unwrap_or_else(PoisonError::into_inner);
        let answered = runtime.block_on(door.exchange(asked, &sent));
        answered.map(answer).map_err(no_answer)
    }
}

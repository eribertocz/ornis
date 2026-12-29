//! The way to the bundled provider of this computer, through the one door of the outbound connections.

use crate::network::issuing_call::{self, Ask};
use ornis_authority::Certificate;
use ornis_configuration::Host;
use ornis_identity::exchange::{Answer, LocalProvider, NoAnswer, Request};
use ornis_local_call::Caller;
use ornis_outbound::{Destination, Endpoint, Exchange, ExchangeError, Limits, Outbound, http, tls_of_roots};
use ornis_random::{Randomness, TaskIdentifier};
use rustls::ClientConfig;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::runtime::Runtime;

/// What one call may take and send. The largest answer is a page of a hundred persons.
const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    body: 4 << 20,
};

/// The bundled provider, reached where it listens on this computer.
pub struct ProviderOfThisComputer {
    outbound: Arc<Outbound>,
    at: Endpoint,
    server: Endpoint,
    tls: Arc<ClientConfig>,
    runtime: Mutex<Runtime>,
}

impl ProviderOfThisComputer {
    /// The provider that listens at `at` and proves with `tls` that it is `server`.
    pub fn new(
        outbound: Arc<Outbound>,
        at: Endpoint,
        server: Endpoint,
        tls: Arc<ClientConfig>,
    ) -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        Ok(Self {
            outbound,
            at,
            server,
            tls,
            runtime: Mutex::new(runtime),
        })
    }
}

impl LocalProvider for ProviderOfThisComputer {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        let to = ornis_outbound::Request {
            destination: Destination::IdentityProvider,
            endpoint: self.at.clone(),
            action: None,
        };
        let asked = Exchange {
            to: &to,
            condition: None,
            server: Some(&self.server),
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
        let answered = runtime.block_on(self.outbound.exchange(asked, &sent));
        answered.map(answer).map_err(no_answer)
    }
}

/// The answer in the words of the door of the provider.
pub(super) fn answer(answer: http::Answer) -> Answer {
    Answer {
        status: answer.status,
        headers: answer.headers,
        body: answer.body,
    }
}

/// Why there is none, in those words.
pub(super) const fn no_answer(error: ExchangeError) -> NoAnswer {
    match error {
        ExchangeError::Outbound(ornis_outbound::OutboundError::AddressRefused) => NoAnswer::AddressRefused,
        ExchangeError::TooLarge => NoAnswer::TooLong,
        ExchangeError::Outbound(_) | ExchangeError::TimedOut | ExchangeError::Broken => NoAnswer::Silent,
    }
}

/// The bundled provider, whose authority may not be made yet when `ornis` starts, and may be made again.
pub struct Reached {
    outbound: Arc<Outbound>,
    server: Endpoint,
    issuing: Arc<dyn Caller>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    known: Mutex<Option<Arc<ProviderOfThisComputer>>>,
}

impl Reached {
    /// The provider at `server`, through `outbound`, whose root the helper at the end of `issuing` has.
    pub fn new(
        outbound: Arc<Outbound>,
        server: Endpoint,
        issuing: Arc<dyn Caller>,
        randomness: Arc<dyn Randomness + Send + Sync>,
    ) -> Self {
        Self {
            outbound,
            server,
            issuing,
            randomness,
            known: Mutex::default(),
        }
    }

    /// The provider, that proves itself with the root of the installation.
    fn provider(&self) -> Option<Arc<ProviderOfThisComputer>> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.is_none() {
            let task = TaskIdentifier::draw(self.randomness.as_ref()).ok()?;
            let authority = issuing_call::ask(self.issuing.as_ref(), task, &Ask::Describe {}).ok()??;
            let root = Certificate::from_pem(&authority.root).ok()?;
            let tls = tls_of_roots(&[root.der().to_vec()]).ok()?;
            let at = Endpoint {
                host: Host::Address(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                port: self.server.port,
            };
            let provider = ProviderOfThisComputer::new(self.outbound.clone(), at, self.server.clone(), tls);
            *known = Some(Arc::new(provider.ok()?));
        }
        known.clone()
    }
}

impl LocalProvider for Reached {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        let provider = self.provider().ok_or(NoAnswer::Silent)?;
        let answered = provider.exchange(request);
        if answered.is_err() {
            // The authority may be another one by now: it is asked again.
            *self.known.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        answered
    }
}

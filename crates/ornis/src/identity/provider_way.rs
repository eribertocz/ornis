//! The way to the bundled provider of this computer, through the one door of the outbound connections.

use ornis_identity::exchange::{Answer, LocalProvider, NoAnswer, Request};
use ornis_outbound::{Destination, Endpoint, Exchange, ExchangeError, Limits, Outbound, http};
use rustls::ClientConfig;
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

//! The way to the public authority, through the one door of the outbound connections (CFG-3, row 3).

use ornis_acme::{Answer, Exchanging, NoAnswer, Request, Transport};
use ornis_configuration::{Configuration, HttpsAddress};
use ornis_outbound::{
    Destination, Endpoint, Exchange, Limits, List, OtherHosts, Outbound, Request as OutboundRequest, system_tls,
};
use rustls::ClientConfig;
use std::sync::Arc;
use std::time::Duration;

/// An answer of an authority is short: the longest is a certificate with its intermediates.
const LIMITS: Limits = Limits {
    time: Duration::from_secs(15),
    body: 256 * 1024,
};

/// The way to the authority of a configuration, and to no other host.
pub struct AuthorityWay {
    outbound: Arc<Outbound>,
    tls: Arc<ClientConfig>,
}

impl AuthorityWay {
    /// The way that `configuration` allows; `None` when this computer has no roots to trust.
    pub fn new(configuration: &Configuration) -> Option<Self> {
        let other = OtherHosts {
            acme_authority: vec![Endpoint::of(&configuration.address.acme_directory)],
            ..OtherHosts::default()
        };
        let tls = system_tls().ok()?;
        let outbound = Outbound::new(configuration, List::new(configuration, other), tls.clone());
        Some(Self::over(Arc::new(outbound), tls))
    }

    /// The same over another door, whose servers prove their names with `tls`, for tests.
    pub fn over(outbound: Arc<Outbound>, tls: Arc<ClientConfig>) -> Self {
        Self { outbound, tls }
    }
}

impl Transport for AuthorityWay {
    fn exchange(&self, authority: &HttpsAddress, request: Request) -> Exchanging {
        let (outbound, tls) = (self.outbound.clone(), self.tls.clone());
        let to = OutboundRequest {
            destination: Destination::AcmeAuthority,
            endpoint: Endpoint::of(authority),
            action: None,
        };
        Box::pin(async move {
            let sent = ornis_outbound::http::Request {
                method: request.method,
                target: request.target,
                headers: request.headers,
                body: request.body,
            };
            let asked = Exchange {
                to: &to,
                condition: None,
                server: None,
                tls: &tls,
                limits: LIMITS,
            };
            let answer = outbound.exchange(asked, &sent).await.map_err(|_| NoAnswer)?;
            Ok(Answer {
                status: answer.status,
                headers: answer.headers,
                body: answer.body,
            })
        })
    }
}

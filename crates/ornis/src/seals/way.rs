//! The way to the time-stamping services, through the one door of the outbound connections (CFG-3, row 6).

use crate::identity::MakeDoor;
use ornis_configuration::StampAddress;
use ornis_outbound::{Destination, Endpoint, Exchange, ExchangeError, Limits, OtherHosts, Request, http};
use ornis_seals::{LONGEST_ANSWER, NoAnswer, TimeStamping};
use rustls::ClientConfig;
use std::sync::Arc;
use std::time::Duration;

/// How long a question may take, whatever the service does (BKP-4.7) [Default].
const LONGEST_QUESTION: Duration = Duration::from_secs(30);

/// The services, wherever they are.
pub struct StampsElsewhere {
    door: MakeDoor,
    tls: Arc<ClientConfig>,
    limits: Limits,
}

impl StampsElsewhere {
    /// Those that prove their names with `tls`, when their addresses are of `https`, through the doors that `door` makes.
    pub const fn new(door: MakeDoor, tls: Arc<ClientConfig>) -> Self {
        let limits = Limits {
            time: LONGEST_QUESTION,
            body: LONGEST_ANSWER,
        };
        Self { door, tls, limits }
    }

    /// The same, whose questions end within `time`.
    #[must_use]
    pub const fn within(mut self, time: Duration) -> Self {
        self.limits.time = time;
        self
    }

    async fn exchange(&self, address: &StampAddress, question: &[u8]) -> Result<http::Answer, ExchangeError> {
        let to = Request {
            destination: Destination::TimeStamps,
            endpoint: Endpoint {
                host: address.host.clone(),
                port: address.port,
            },
            action: None,
        };
        // The row is open for the service that is asked, and for no longer than this answer.
        let door = (self.door)(OtherHosts {
            time_stamps: vec![to.endpoint.clone()],
            ..OtherHosts::default()
        });
        let target = if address.path.is_empty() { "/" } else { &address.path };
        let sent = http::Request {
            method: "POST".to_owned(),
            target: target.to_owned(),
            body: question.to_vec(),
            ..http::Request::default()
        }
        .header("content-type", "application/timestamp-query")
        .header("accept", "application/timestamp-reply");
        if !address.is_secure {
            return door.exchange_signed(&to, &sent, self.limits).await;
        }
        let asked = Exchange {
            to: &to,
            condition: None,
            server: None,
            tls: &self.tls,
            limits: self.limits,
        };
        door.exchange(asked, &sent).await
    }
}

impl TimeStamping for StampsElsewhere {
    fn ask(&self, address: &str, question: &[u8]) -> Result<Vec<u8>, NoAnswer> {
        let address = StampAddress::parse(address).ok_or(NoAnswer::Silent)?;
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
        let runtime = runtime.map_err(|_| NoAnswer::Silent)?;
        let answer = runtime.block_on(self.exchange(&address, question));
        let answer = answer.map_err(|error| match error {
            ExchangeError::TooLarge => NoAnswer::TooLong,
            ExchangeError::Outbound(_) | ExchangeError::TimedOut | ExchangeError::Broken => NoAnswer::Silent,
        })?;
        match answer.status {
            200 => Ok(answer.body),
            status => Err(NoAnswer::Status(status)),
        }
    }
}

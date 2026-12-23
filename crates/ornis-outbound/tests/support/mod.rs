//! A door over a network in memory, and the runtimes of the tests.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::Monotonic;
use ornis_configuration::{Configuration, Host};
use ornis_outbound::{Destination, Endpoint, List, OtherHosts, Outbound, Request, SimulatedNetwork, system_tls};
use rustls::ClientConfig;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

/// The clock of the timers of `tokio`, which a test may stop and move.
pub struct TimerClock(tokio::time::Instant);

impl TimerClock {
    pub fn new() -> Self {
        Self(tokio::time::Instant::now())
    }
}

impl Monotonic for TimerClock {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}

pub fn configuration(text: &str) -> Configuration {
    Configuration::parse(text.as_bytes()).expect("a valid configuration")
}

pub fn endpoint(host: &str, port: u16) -> Endpoint {
    Endpoint {
        host: Host::parse(host).expect("a host"),
        port,
    }
}

pub fn request(destination: Destination, host: &str, port: u16) -> Request {
    Request {
        destination,
        endpoint: endpoint(host, port),
        action: None,
    }
}

pub fn tls() -> Arc<ClientConfig> {
    system_tls().expect("the roots of the system")
}

pub fn simulated(text: &str, other: OtherHosts) -> (Outbound, SimulatedNetwork) {
    let network = SimulatedNetwork::default();
    let configuration = configuration(text);
    let list = List::new(&configuration, other);
    (
        Outbound::over(
            &configuration,
            list,
            tls(),
            Box::new(network.clone()),
            Arc::new(TimerClock::new()),
        ),
        network,
    )
}

/// Run `test` to its end.
pub fn block_on<T>(test: impl Future<Output = T>) -> T {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build();
    runtime.expect("a runtime").block_on(test)
}

/// Run `test` to its end, with a clock that jumps to the next wait.
pub fn block_on_paused<T>(test: impl Future<Output = T>) -> T {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().start_paused(true).build();
    runtime.expect("a runtime").block_on(test)
}

pub fn address(text: &str) -> IpAddr {
    text.parse().expect("an address")
}

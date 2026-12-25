//! How often one source may try a link (IDP-8.3).

use ornis_clock::Monotonic;
use std::collections::{BTreeMap, VecDeque};
use std::net::{IpAddr, Ipv6Addr};
use std::time::Duration;

/// The most attempts of one source in [`WINDOW`] [Default].
pub const MOST_ATTEMPTS: usize = 10;
/// The time in which they are counted.
pub const WINDOW: Duration = Duration::from_secs(60);
/// The most sources that are remembered: more than the devices of any office. When they are all recent, a new one
/// waits.
const MOST_SOURCES: usize = 4_096;

/// The attempts of the last minute.
#[derive(Debug, Default)]
pub(crate) struct Attempts {
    sources: BTreeMap<IpAddr, VecDeque<Duration>>,
}

/// The source of `address`: a device of IPv6 has a whole network of 64 bits.
fn source(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(address) => {
            let network = u128::from(address) & !u128::from(u64::MAX);
            IpAddr::V6(Ipv6Addr::from(network))
        }
        address => address,
    }
}

impl Attempts {
    /// Count one attempt of `address`; whether it is allowed.
    pub fn allows(&mut self, address: IpAddr, clock: &dyn Monotonic) -> bool {
        let now = clock.elapsed();
        self.sources.retain(|_, attempts| {
            attempts.retain(|instant| now.saturating_sub(*instant) < WINDOW);
            !attempts.is_empty()
        });
        let source = source(address);
        if self.sources.len() >= MOST_SOURCES && !self.sources.contains_key(&source) {
            return false;
        }
        let attempts = self.sources.entry(source).or_default();
        let is_allowed = attempts.len() < MOST_ATTEMPTS;
        if is_allowed {
            attempts.push_back(now);
        }
        is_allowed
    }
}

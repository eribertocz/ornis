//! What the firewall lets in (NET-5.1, NET-5.2, PRC-7.8), as values: the ranges of the internal network,
//! and who reaches each port.

use ornis_configuration::NetworkRange;
use std::fmt;

/// The code of a range that is not private (NET-5.1).
pub const RANGE_PUBLIC: &str = "ORN_NET_RANGE_PUBLIC";

/// Where a range may lie: RFC 1918, RFC 4193, RFC 6598, link-local and loopback (NET-5.1).
const PRIVATE: [&str; 9] = [
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "fc00::/7",
    "100.64.0.0/10",
    "169.254.0.0/16",
    "fe80::/10",
    "127.0.0.0/8",
    "::1/128",
];
/// The ranges that every listener accepts whatever the administrator adds.
const ALWAYS: [&str; 4] = ["169.254.0.0/16", "fe80::/10", "127.0.0.0/8", "::1/128"];

/// A range that is not a private one: `ORN_NET_RANGE_PUBLIC`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeRefused(pub String);

impl RangeRefused {
    /// The code of the registry.
    pub const fn code(&self) -> &'static str {
        RANGE_PUBLIC
    }
}

impl fmt::Display for RangeRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{RANGE_PUBLIC} {}", self.0)
    }
}

impl std::error::Error for RangeRefused {}

/// The length of the prefix of `range`.
fn prefix(range: &NetworkRange) -> u8 {
    let text = range.to_string();
    text.rsplit('/')
        .next()
        .and_then(|prefix| prefix.parse().ok())
        .unwrap_or(0)
}

/// The first address of `range`.
fn first(range: &NetworkRange) -> Option<std::net::IpAddr> {
    range.to_string().split('/').next()?.parse().ok()
}

/// Whether every address of `inner` is in `outer`.
fn lies_in(inner: &NetworkRange, outer: &NetworkRange) -> bool {
    prefix(inner) >= prefix(outer) && first(inner).is_some_and(|address| outer.contains(address))
}

/// The ranges that the listeners accept: never empty, each a private one, and none inside another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranges(Vec<NetworkRange>);

impl Ranges {
    /// The ranges `texts`, and those that every listener accepts. The first that is not a range or that
    /// is not private is refused, and nothing is accepted then (NET-5.1).
    pub fn parse<'text>(texts: impl IntoIterator<Item = &'text str>) -> Result<Self, RangeRefused> {
        let known = |texts: &[&str]| -> Vec<NetworkRange> {
            texts.iter().filter_map(|text| NetworkRange::parse(text)).collect()
        };
        let private = known(&PRIVATE);
        let mut ranges = known(&ALWAYS);
        for text in texts {
            let range = NetworkRange::parse(text)
                .filter(|range| private.iter().any(|private| lies_in(range, private)))
                .ok_or_else(|| RangeRefused(text.to_owned()))?;
            ranges.push(range);
        }
        let mut kept: Vec<NetworkRange> = Vec::new();
        ranges.sort_by_key(prefix);
        for range in ranges {
            if !kept.iter().any(|wider| lies_in(&range, wider)) {
                kept.push(range);
            }
        }
        kept.sort_by_key(first);
        Ok(Self(kept))
    }

    /// The ranges, in the order of their addresses, those of IPv4 first.
    pub fn all(&self) -> &[NetworkRange] {
        &self.0
    }

    /// The ranges of one family, as texts, without those of the loopback: no firewall sees its packets.
    #[cfg(any(target_os = "linux", windows))]
    pub(crate) fn of_family(&self, is_v4: bool) -> Vec<String> {
        let of_family = self
            .0
            .iter()
            .filter(|range| first(range).is_some_and(|address| address.is_ipv4() == is_v4 && !address.is_loopback()));
        of_family.map(ToString::to_string).collect()
    }
}

/// The transport of a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Transport {
    /// TCP.
    Tcp,
    /// UDP.
    Udp,
}

impl Transport {
    /// Its name, as every firewall writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
        }
    }
}

/// Who reaches a port from another computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The ranges of the internal network (NET-5.1).
    Internal,
    /// Everybody, once an administrator opened the installation to the internet (NET-5.2).
    Everybody,
    /// Nobody: the service is open for `ornis` only (PRC-7.8).
    Nobody,
}

/// One port of the installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    /// Its transport.
    pub transport: Transport,
    /// Its number.
    pub number: u16,
    /// Who reaches it.
    pub reach: Reach,
}

/// What `ornis` asks of the firewall: the ranges and its own ports, and nothing of any other port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    /// The ranges of the internal network.
    pub ranges: Ranges,
    /// The ports.
    pub ports: Vec<Port>,
}

#[cfg(target_os = "linux")]
impl Policy {
    /// The numbers of the ports of `transport` that other computers reach as `reach` says.
    pub(crate) fn numbers(&self, transport: Transport, reach: Reach) -> Vec<u16> {
        let ports = self.ports.iter();
        ports
            .filter(|port| port.transport == transport && port.reach == reach)
            .map(|port| port.number)
            .collect()
    }
}

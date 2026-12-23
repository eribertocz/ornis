//! The ranges of the internal network (NET-5.1).

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// A range of IP addresses in CIDR form: its first address and the length of its prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkRange {
    first: IpAddr,
    prefix: u8,
}

impl NetworkRange {
    /// The range `text`, such as `192.168.0.0/16`. The bits after the prefix are zero: anything
    /// else is one address of a range, not a range.
    pub fn parse(text: &str) -> Option<Self> {
        let (address, prefix) = text.split_once('/')?;
        let plain = prefix.len() <= 3 && prefix.bytes().all(|byte| byte.is_ascii_digit());
        let plain = plain && (prefix == "0" || !prefix.starts_with('0'));
        let range = Self {
            first: address.parse().ok()?,
            prefix: plain.then(|| prefix.parse().ok()).flatten()?,
        };
        let width = if range.first.is_ipv4() { 32 } else { 128 };
        (range.prefix <= width && range.masked(range.first) == range.first).then_some(range)
    }

    /// `address` with the bits after the prefix set to zero.
    fn masked(&self, address: IpAddr) -> IpAddr {
        match address {
            IpAddr::V4(address) => {
                let mask = u32::MAX.checked_shl(32 - u32::from(self.prefix.min(32))).unwrap_or(0);
                Ipv4Addr::from_bits(address.to_bits() & mask).into()
            }
            IpAddr::V6(address) => {
                let mask = u128::MAX
                    .checked_shl(128 - u32::from(self.prefix.min(128)))
                    .unwrap_or(0);
                Ipv6Addr::from_bits(address.to_bits() & mask).into()
            }
        }
    }

    /// Whether `address` is in the range.
    pub fn contains(&self, address: IpAddr) -> bool {
        address.is_ipv4() == self.first.is_ipv4() && self.masked(address) == self.first
    }

    const fn v4(a: u8, b: u8, prefix: u8) -> Self {
        Self {
            first: IpAddr::V4(Ipv4Addr::new(a, b, 0, 0)),
            prefix,
        }
    }

    const fn v6(first: u16, last: u16, prefix: u8) -> Self {
        Self {
            first: IpAddr::V6(Ipv6Addr::new(first, 0, 0, 0, 0, 0, 0, last)),
            prefix,
        }
    }

    /// The internal ranges when the file gives none: RFC 1918, RFC 4193, link-local and loopback.
    pub const INTERNAL: [Self; 8] = [
        Self::v4(10, 0, 8),
        Self::v4(172, 16, 12),
        Self::v4(192, 168, 16),
        Self::v6(0xfc00, 0, 7),
        Self::v4(169, 254, 16),
        Self::v6(0xfe80, 0, 10),
        Self::v4(127, 0, 8),
        Self::v6(0, 1, 128),
    ];
}

impl fmt::Display for NetworkRange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.first, self.prefix)
    }
}

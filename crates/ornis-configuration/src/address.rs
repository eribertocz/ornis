//! The forms of the addresses (CFG-1.3) and of a reference to a secret (CFG-1.2).

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// A host: a DNS name in lower case, or an IP address.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Host {
    /// A DNS name.
    Name(String),
    /// An IP address.
    Address(IpAddr),
}

impl Host {
    /// The DNS name `text`: labels of letters, digits and hyphens, at most 253 characters.
    pub fn name(text: &str) -> Option<Self> {
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        let label = |label: &str| {
            let ends = !label.starts_with('-') && !label.ends_with('-');
            (1..=63).contains(&label.len()) && ends && label.bytes().all(allowed)
        };
        let last = text.rsplit('.').next()?;
        // A last label of digits only is a wrong IPv4 address, not a name.
        let name = text.len() <= 253 && text.split('.').all(label) && !last.bytes().all(|byte| byte.is_ascii_digit());
        name.then(|| Self::Name(text.to_ascii_lowercase()))
    }

    /// The host `text` of an address, where an IPv6 address stands between brackets.
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(inside) = text.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            return inside
                .parse::<Ipv6Addr>()
                .ok()
                .map(|address| Self::Address(address.into()));
        }
        let address = text.parse::<Ipv4Addr>().ok();
        address
            .map(|address| Self::Address(address.into()))
            .or_else(|| Self::name(text))
    }
}

impl fmt::Display for Host {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => formatter.write_str(name),
            Self::Address(IpAddr::V4(address)) => address.fmt(formatter),
            Self::Address(IpAddr::V6(address)) => write!(formatter, "[{address}]"),
        }
    }
}

/// A host and a port, `default` when `text` gives none.
fn host_and_port(text: &str, default: u16) -> Option<(Host, u16)> {
    let port_at = text.rfind(':').filter(|at| !text[*at..].contains(']'));
    let Some(at) = port_at else {
        return Some((Host::parse(text)?, default));
    };
    let digits = &text[at + 1..];
    let plain = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    let port = plain.then(|| digits.parse::<u16>().ok()).flatten()?;
    (port > 0).then_some((Host::parse(&text[..at])?, port))
}

/// What follows the scheme of an address without user, password, query or fragment: its host, its port, `default` when it gives
/// none, and its path, empty or from its first `/`.
fn after_scheme(rest: &str, default: u16) -> Option<(Host, u16, &str)> {
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@%/".contains(&byte);
    // `@` in the host part would be a user; `?` and `#` begin a query and a fragment.
    if authority.contains('@') || !path.bytes().all(allowed) {
        return None;
    }
    let (host, port) = host_and_port(authority, default)?;
    Some((host, port, path))
}

/// An `https` address without user, password, query or fragment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpsAddress {
    /// The host.
    pub host: Host,
    /// The port, 443 when the address gives none.
    pub port: u16,
    /// The path, empty or from its first `/`.
    pub path: String,
    written: String,
}

impl HttpsAddress {
    /// The address `text`.
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        let rest = scheme.eq_ignore_ascii_case("https").then_some(rest)?;
        let (host, port, path) = after_scheme(rest, 443)?;
        Some(Self {
            host,
            port,
            path: path.to_owned(),
            written: text.to_owned(),
        })
    }

    /// The address exactly as the file writes it: an issuer is compared byte for byte.
    pub fn as_str(&self) -> &str {
        &self.written
    }
}

impl HttpsAddress {
    /// The public authority that `ornis` uses when the file names none (NET-3.1).
    pub(crate) fn public_authority() -> Self {
        const HOST: &str = "acme-v02.api.letsencrypt.org";
        const PATH: &str = "/directory";
        Self {
            host: Host::Name(HOST.to_owned()),
            port: 443,
            path: PATH.to_owned(),
            written: format!("https://{HOST}{PATH}"),
        }
    }
}

/// The address of a time-stamping service, the only one that may be of `http`: what it answers is signed (BKP-4.7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StampAddress {
    /// Whether it is of `https`.
    pub is_secure: bool,
    /// The host.
    pub host: Host,
    /// The port, that of its scheme when the address gives none.
    pub port: u16,
    /// The path, empty or from its first `/`.
    pub path: String,
    written: String,
}

impl StampAddress {
    /// The two of the default, of different companies (BKP-4.2).
    pub(crate) fn of_two_companies() -> [Self; 2] {
        ["timestamp.digicert.com", "timestamp.sectigo.com"].map(|host| Self {
            is_secure: false,
            host: Host::Name(host.to_owned()),
            port: 80,
            path: String::new(),
            written: format!("http://{host}"),
        })
    }

    /// The address `text`.
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        let is_secure = scheme.eq_ignore_ascii_case("https");
        if !is_secure && !scheme.eq_ignore_ascii_case("http") {
            return None;
        }
        let (host, port, path) = after_scheme(rest, if is_secure { 443 } else { 80 })?;
        Some(Self {
            is_secure,
            host,
            port,
            path: path.to_owned(),
            written: text.to_owned(),
        })
    }

    /// The address as the file writes it.
    pub fn as_str(&self) -> &str {
        &self.written
    }
}

/// The DNS server of the customer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsServer {
    /// The host.
    pub host: Host,
    /// The port, 53 when the file gives none.
    pub port: u16,
}

impl DnsServer {
    /// The server `text`, `host` or `host:port`.
    pub fn parse(text: &str) -> Option<Self> {
        let (host, port) = host_and_port(text, 53)?;
        Some(Self { host, port })
    }
}

impl fmt::Display for DnsServer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.host, self.port)
    }
}

/// A name of DNS that is not that of a host, such as a zone or a key: its labels may also have `_`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsName(String);

impl DnsName {
    /// The name `text`, in lower case.
    pub fn parse(text: &str) -> Option<Self> {
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
        let label = |label: &str| (1..=63).contains(&label.len()) && label.bytes().all(allowed);
        let is_name = text.len() <= 253 && text.split('.').all(label);
        is_name.then(|| Self(text.to_ascii_lowercase()))
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The mail server of the customer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailServer {
    /// The host.
    pub host: Host,
    /// The port, 465 when the file gives none.
    pub port: u16,
}

impl MailServer {
    /// The server `text`, `host` or `host:port`.
    pub fn parse(text: &str) -> Option<Self> {
        let (host, port) = host_and_port(text, 465)?;
        Some(Self { host, port })
    }
}

/// A reference to a secret, `secret:<name>` (CFG-1.2): the name of a file of the secret places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretReference(String);

impl SecretReference {
    /// The reference `text`; anything else may be the secret itself, and is refused.
    pub fn parse(text: &str) -> Option<Self> {
        let name = text.strip_prefix("secret:")?;
        crate::values::is_identifier(name).then(|| Self(name.to_owned()))
    }

    /// The name of the secret.
    pub fn name(&self) -> &str {
        &self.0
    }
}

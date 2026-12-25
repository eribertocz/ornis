//! The list of CFG-3: who may be reached, and when.

use ornis_configuration::{Configuration, Host, HttpsAddress};
use ornis_random::TaskIdentifier;
use std::fmt;

/// The hosts of GitHub that rows 1 and 2 name (DLV-14.2).
const GITHUB: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// A row of the table of CFG-3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Destination {
    /// Row 1: the compatibility table of the latest release of `ornis`.
    Table,
    /// Row 2: the release files of a row.
    ReleaseFiles,
    /// Row 3: the ACME authority.
    AcmeAuthority,
    /// Row 4: the DNS provider of the customer.
    DnsProvider,
    /// Row 5: the identity provider.
    IdentityProvider,
    /// Row 6: the time-stamping services.
    TimeStamps,
    /// Row 7: the mail server of the customer.
    MailServer,
}

/// When a row is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Needed to work.
    Always,
    /// Only after the administrator chose it.
    Chosen,
    /// Only while an action of an administrator runs, or when the administrator chose it.
    Action,
}

impl Destination {
    /// Every row, in the order of the table.
    pub const ALL: [Self; 7] = [
        Self::Table,
        Self::ReleaseFiles,
        Self::AcmeAuthority,
        Self::DnsProvider,
        Self::IdentityProvider,
        Self::TimeStamps,
        Self::MailServer,
    ];

    /// The kind of the row.
    pub const fn kind(self) -> Kind {
        match self {
            Self::IdentityProvider => Kind::Always,
            Self::ReleaseFiles => Kind::Action,
            Self::Table | Self::AcmeAuthority | Self::DnsProvider | Self::TimeStamps | Self::MailServer => Kind::Chosen,
        }
    }
}

/// A host and a port.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Endpoint {
    /// The host.
    pub host: Host,
    /// The port.
    pub port: u16,
}

impl Endpoint {
    /// The endpoint of an `https` address.
    pub fn of(address: &HttpsAddress) -> Self {
        Self {
            host: address.host.clone(),
            port: address.port,
        }
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.host, self.port)
    }
}

/// The hosts that the program gives at start from the configuration, because CFG-3 names none
/// (CFG-3.4). A row without hosts is closed.
#[derive(Clone, Debug, Default)]
pub struct OtherHosts {
    /// Row 3.
    pub acme_authority: Vec<Endpoint>,
    /// Row 4.
    pub dns_provider: Vec<Endpoint>,
    /// Row 5, besides that of `identity.issuer`: the bundled provider, or the other hosts that
    /// the discovery document of the issuer names.
    pub identity_provider: Vec<Endpoint>,
    /// Row 6.
    pub time_stamps: Vec<Endpoint>,
}

/// What a caller asks: a connection for one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The row that allows it.
    pub destination: Destination,
    /// Where to.
    pub endpoint: Endpoint,
    /// The action of an administrator that runs now and needs it, when there is one.
    pub action: Option<TaskIdentifier>,
}

/// The rows as the configuration leaves them.
#[derive(Clone, Debug)]
pub struct List {
    table: bool,
    release_files_by_night: bool,
    mail_server: Vec<Endpoint>,
    other: OtherHosts,
}

impl List {
    /// The list of the installation configured by `configuration`, with its `other` hosts.
    pub fn new(configuration: &Configuration, mut other: OtherHosts) -> Self {
        let network = &configuration.network;
        other
            .identity_provider
            .extend(configuration.identity.issuer.iter().map(Endpoint::of));
        let mail_server = configuration.mail.server.iter().map(|server| Endpoint {
            host: server.host.clone(),
            port: server.port,
        });
        Self {
            table: network.version_check,
            release_files_by_night: configuration.security_at_night,
            mail_server: mail_server.collect(),
            other,
        }
    }

    /// Whether the list allows `request` now.
    pub fn allows(&self, request: &Request) -> bool {
        let endpoint = &request.endpoint;
        let github =
            || endpoint.port == 443 && matches!(&endpoint.host, Host::Name(name) if GITHUB.contains(&name.as_str()));
        match request.destination {
            Destination::Table => self.table && github(),
            Destination::ReleaseFiles => (request.action.is_some() || self.release_files_by_night) && github(),
            Destination::AcmeAuthority => self.other.acme_authority.contains(endpoint),
            Destination::DnsProvider => self.other.dns_provider.contains(endpoint),
            Destination::IdentityProvider => self.other.identity_provider.contains(endpoint),
            Destination::TimeStamps => self.other.time_stamps.contains(endpoint),
            Destination::MailServer => self.mail_server.contains(endpoint),
        }
    }
}

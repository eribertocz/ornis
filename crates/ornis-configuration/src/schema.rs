//! The keys of CFG-2: the one schema of `ornis.toml` and of the answers file.

use crate::address::{DnsName, DnsServer, Host, HttpsAddress, MailServer, StampAddress};
use crate::keys::Keys;
use crate::problem::ConfigurationError;
use crate::ranges::NetworkRange;
use crate::values::{
    AddressKind, Devices, DnsKeyAlgorithm, IdentityPath, InstallationName, MailSecurity, OutsideCopy, is_identifier,
};
use ornis_catalog::Language;
use ornis_clock::HourOfDay;
use ornis_durable::{Disk, FileName};
use std::path::{Path, PathBuf};
use toml::de::DeValue;

/// The file of the configuration folder.
pub const CONFIGURATION_FILE: &str = "ornis.toml";

/// The quiet hour when the file gives none (PRC-4.1).
const QUIET_HOUR: HourOfDay = match HourOfDay::new(2, 30) {
    Some(hour) => hour,
    None => HourOfDay::MIDNIGHT,
};

/// What to write in a key of an `https` address, of a DNS name, of a folder, and of a name (CFG-1.5).
const ADDRESS: &str = r#""https://name.company.example""#;
const DOMAIN: &str = r#""company.example""#;
const FOLDER: &str = r#""/srv/copies", 'D:\copies'"#;
const NAME: &str = r#""name""#;

/// Every key of CFG-2, in its order: no other list of them exists.
pub const KEYS: [&str; 36] = [
    "language",
    "installation.name",
    "installation.organization",
    "installation.devices",
    "address.kind",
    "address.domain",
    "address.dns_provider",
    "address.acme_directory",
    "address.dns_server",
    "address.dns_zone",
    "address.dns_key_name",
    "address.dns_key_algorithm",
    "identity.path",
    "identity.issuer",
    "identity.console_client",
    "roles.reader.group",
    "roles.author.group",
    "roles.administrator.group",
    "roles.auditor.group",
    "backup.folder",
    "backup.daily_kept",
    "backup.weekly_kept",
    "schedule.quiet_hour",
    "seals.outside_copy",
    "seals.folder",
    "seals.timestamp_services",
    "upgrades.security_at_night",
    "exposure.internet",
    "access.token_lifetime_seconds",
    "network.internal_ranges",
    "network.proxy",
    "connections.version_check",
    "mail.server",
    "mail.security",
    "mail.sender",
    "mail.user",
];

/// The installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    /// `installation.name`; without it, `ornis-<organization>`, which the first start proposes.
    pub name: Option<InstallationName>,
    /// `installation.organization`: the name as a person wrote it, only to be shown.
    pub organization: Option<String>,
    /// `installation.devices`.
    pub devices: Devices,
}

/// The address and its certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// `address.kind`.
    pub kind: AddressKind,
    /// `address.domain`.
    pub domain: Option<Host>,
    /// `address.dns_provider`: `rfc2136` or the key of a guide.
    pub dns_provider: Option<String>,
    /// `address.acme_directory`: the public authority (NET-3.1).
    pub acme_directory: HttpsAddress,
    /// `address.dns_server`: where the challenge records are written (NET-3.7).
    pub dns_server: Option<DnsServer>,
    /// `address.dns_zone`: the zone of those records.
    pub dns_zone: Option<DnsName>,
    /// `address.dns_key_name`. The key itself is only in the issuing helper (NET-3.8).
    pub dns_key_name: Option<DnsName>,
    /// `address.dns_key_algorithm`.
    pub dns_key_algorithm: DnsKeyAlgorithm,
}

/// The identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// `identity.path`.
    pub path: IdentityPath,
    /// `identity.issuer`.
    pub issuer: Option<HttpsAddress>,
    /// `identity.console_client`: the client that a company provider gave to the console (IDP-7.2).
    pub console_client: Option<String>,
}

/// The mail server of the customer. Its password is a secret of `ornis`, never a value here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mail {
    /// `mail.server`.
    pub server: Option<MailServer>,
    /// `mail.security`.
    pub security: MailSecurity,
    /// `mail.sender`.
    pub sender: Option<String>,
    /// `mail.user`; without it `ornis` signs in to no mail server.
    pub user: Option<String>,
}

/// `roles.<role>.group`: the group of the company provider that gives each role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleGroups {
    /// The group of the readers.
    pub reader: Option<String>,
    /// The group of the authors.
    pub author: Option<String>,
    /// The group of the administrators.
    pub administrator: Option<String>,
    /// The group of the auditors.
    pub auditor: Option<String>,
}

/// The backups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    /// `backup.folder`.
    pub folder: Option<PathBuf>,
    /// `backup.daily_kept`.
    pub daily_kept: u32,
    /// `backup.weekly_kept`.
    pub weekly_kept: u32,
}

/// The network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    /// `exposure.internet`.
    pub internet: bool,
    /// `network.internal_ranges`.
    pub internal_ranges: Vec<NetworkRange>,
    /// `network.proxy`.
    pub proxy: Option<HttpsAddress>,
    /// `connections.version_check`.
    pub version_check: bool,
}

/// The outside copy of the seals (BKP-4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seals {
    /// `seals.outside_copy`.
    pub outside_copy: Option<OutsideCopy>,
    /// `seals.folder`.
    pub folder: Option<PathBuf>,
    /// `seals.timestamp_services`: two, on two hosts. Nothing is asked of them before a person chose it (BKP-4.2).
    pub timestamp_services: [StampAddress; 2],
}

/// A valid configuration, with the defaults of CFG-2 where the file has no key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Configuration {
    /// `language`; without it, that of the system.
    pub language: Option<Language>,
    /// The installation.
    pub installation: Installation,
    /// Its address.
    pub address: Address,
    /// Its identities.
    pub identity: Identity,
    /// The groups of the roles.
    pub roles: RoleGroups,
    /// The backups.
    pub backup: Backup,
    /// `schedule.quiet_hour`.
    pub quiet_hour: HourOfDay,
    /// The outside copy of the seals.
    pub seals: Seals,
    /// `upgrades.security_at_night`.
    pub security_at_night: bool,
    /// `access.token_lifetime_seconds`.
    pub token_lifetime_seconds: u32,
    /// The network.
    pub network: Network,
    /// The mail.
    pub mail: Mail,
}

fn group(text: &str) -> Option<String> {
    let valid = !text.trim().is_empty() && !text.chars().any(char::is_control);
    valid.then(|| text.to_owned())
}

fn folder(text: &str) -> Option<PathBuf> {
    let valid = Path::new(text).is_absolute() && !text.chars().any(char::is_control);
    valid.then(|| text.into())
}

fn ranges(value: &DeValue<'_>) -> Option<Vec<NetworkRange>> {
    let ranges = value.as_array()?.iter();
    ranges
        .map(|range| NetworkRange::parse(range.get_ref().as_str()?))
        .collect()
}

/// Two services on two hosts, so that one alone neither fails for both nor signs for both.
fn timestamp_services(value: &DeValue<'_>) -> Option<[StampAddress; 2]> {
    let services = value.as_array()?.iter();
    let services: Option<Vec<StampAddress>> = services
        .map(|one| StampAddress::parse(one.get_ref().as_str()?))
        .collect();
    let services: [StampAddress; 2] = services?.try_into().ok()?;
    (services[0].host != services[1].host).then_some(services)
}

impl Configuration {
    /// The configuration of the folder `folder`, from its file `ornis.toml`.
    pub fn of_folder(folder: &dyn Disk) -> Result<Self, ConfigurationError> {
        let file = FileName::new(CONFIGURATION_FILE).ok_or(ConfigurationError::Unreadable)?;
        let bytes = folder.read(&file).ok().flatten();
        Self::parse(&bytes.ok_or(ConfigurationError::Unreadable)?)
    }

    /// The configuration that `bytes` writes in TOML 1.1: the content of `ornis.toml` or of an
    /// answers file (INS-3.2).
    pub fn parse(bytes: &[u8]) -> Result<Self, ConfigurationError> {
        let mut keys = Keys::read(bytes, &KEYS)?;
        let configuration = Self {
            language: keys.word("language", &["es", "en"], Language::of_code),
            installation: installation(&mut keys),
            address: address(&mut keys),
            identity: identity(&mut keys),
            roles: RoleGroups {
                reader: keys.text("roles.reader.group", NAME, group),
                author: keys.text("roles.author.group", NAME, group),
                administrator: keys.text("roles.administrator.group", NAME, group),
                auditor: keys.text("roles.auditor.group", NAME, group),
            },
            backup: Backup {
                folder: keys.text("backup.folder", FOLDER, folder),
                daily_kept: keys.number("backup.daily_kept", "1, 2, 3 …", (1, 31)).unwrap_or(7),
                weekly_kept: keys.number("backup.weekly_kept", "0, 1, 2 …", (0, 52)).unwrap_or(4),
            },
            quiet_hour: keys
                .text("schedule.quiet_hour", r#""02:30""#, HourOfDay::parse)
                .unwrap_or(QUIET_HOUR),
            seals: Seals {
                outside_copy: keys.word("seals.outside_copy", OutsideCopy::WORDS, OutsideCopy::parse),
                folder: keys.text("seals.folder", FOLDER, folder),
                timestamp_services: keys
                    .take(
                        "seals.timestamp_services",
                        r#"["http://one.example", "http://two.example"]"#,
                        timestamp_services,
                    )
                    .unwrap_or_else(StampAddress::of_two_companies),
            },
            security_at_night: keys.flag("upgrades.security_at_night", true),
            token_lifetime_seconds: keys
                .number("access.token_lifetime_seconds", "60 … 300", (60, 300))
                .unwrap_or(300),
            network: network(&mut keys),
            mail: mail(&mut keys),
        };
        keys.finish()?;
        Ok(configuration)
    }
}

/// The name `text` of an organization: 1 to 100 characters, none of control.
fn organization(text: &str) -> Option<String> {
    let is_short = (1..=100).contains(&text.chars().count());
    (is_short && !text.chars().any(char::is_control)).then(|| text.to_owned())
}

fn installation(keys: &mut Keys<'_>) -> Installation {
    Installation {
        name: keys.text("installation.name", r#""ornis-company""#, InstallationName::parse),
        organization: keys.text("installation.organization", r#""Example Company""#, organization),
        devices: keys
            .word("installation.devices", Devices::WORDS, Devices::parse)
            .unwrap_or(Devices::ThisComputer),
    }
}

fn address(keys: &mut Keys<'_>) -> Address {
    let provider = |text: &str| is_identifier(text).then(|| text.to_owned());
    Address {
        kind: keys
            .word("address.kind", AddressKind::WORDS, AddressKind::parse)
            .unwrap_or(AddressKind::Internal),
        domain: keys.text("address.domain", DOMAIN, Host::name),
        dns_provider: keys.text("address.dns_provider", r#""rfc2136""#, provider),
        acme_directory: keys
            .text("address.acme_directory", ADDRESS, HttpsAddress::parse)
            .unwrap_or_else(HttpsAddress::public_authority),
        dns_server: keys.text(
            "address.dns_server",
            r#""192.0.2.10", "192.0.2.10:53""#,
            DnsServer::parse,
        ),
        dns_zone: keys.text("address.dns_zone", DOMAIN, DnsName::parse),
        dns_key_name: keys.text("address.dns_key_name", r#""ornis-key.company.example""#, DnsName::parse),
        dns_key_algorithm: keys
            .word(
                "address.dns_key_algorithm",
                DnsKeyAlgorithm::WORDS,
                DnsKeyAlgorithm::parse,
            )
            .unwrap_or(DnsKeyAlgorithm::HmacSha256),
    }
}

fn identity(keys: &mut Keys<'_>) -> Identity {
    Identity {
        path: keys
            .word("identity.path", IdentityPath::WORDS, IdentityPath::parse)
            .unwrap_or(IdentityPath::Bundled),
        issuer: keys.text("identity.issuer", ADDRESS, HttpsAddress::parse),
        console_client: keys.text("identity.console_client", NAME, group),
    }
}

fn network(keys: &mut Keys<'_>) -> Network {
    Network {
        internet: keys.flag("exposure.internet", false),
        internal_ranges: keys
            .take("network.internal_ranges", r#"["10.0.0.0/8", "fd00::/8"]"#, ranges)
            .unwrap_or_else(|| NetworkRange::INTERNAL.to_vec()),
        proxy: keys.text("network.proxy", ADDRESS, HttpsAddress::parse),
        version_check: keys.flag("connections.version_check", true),
    }
}

fn mail(keys: &mut Keys<'_>) -> Mail {
    Mail {
        server: keys.text(
            "mail.server",
            r#""mail.company.example", "mail.company.example:465""#,
            MailServer::parse,
        ),
        security: keys
            .word("mail.security", MailSecurity::WORDS, MailSecurity::parse)
            .unwrap_or(MailSecurity::Tls),
        sender: keys.text("mail.sender", r#""ornis@company.example""#, mail_address),
        user: keys.text("mail.user", NAME, group),
    }
}

/// `text` when it has the form of a mail address: one `@` with something at each side, and nothing that ends a
/// line or a name of a message.
fn mail_address(text: &str) -> Option<String> {
    let (local, domain) = text.split_once('@')?;
    let is_plain = |part: &str| {
        let refused = |letter: char| letter.is_whitespace() || letter.is_control() || "<>@,;:\"\\()".contains(letter);
        !part.is_empty() && !part.contains(refused)
    };
    (is_plain(local) && is_plain(domain)).then(|| text.to_owned())
}

//! The keys of CFG-2: the one schema of `ornis.toml` and of the answers file.

use crate::address::{Host, HttpsAddress, MailServer};
use crate::keys::Keys;
use crate::problem::ConfigurationError;
use crate::ranges::NetworkRange;
use crate::values::{AddressKind, Devices, IdentityPath, InstallationName, OutsideCopy, is_identifier};
use ornis_catalog::Language;
use ornis_clock::HourOfDay;
use ornis_durable::{Disk, FileName};
use std::path::{Path, PathBuf};
use toml::Value;

/// The file of the configuration folder.
pub const CONFIGURATION_FILE: &str = "ornis.toml";

/// The quiet hour when the file gives none (PRC-4.1).
const QUIET_HOUR: HourOfDay = match HourOfDay::new(2, 30) {
    Some(hour) => hour,
    None => HourOfDay::MIDNIGHT,
};

/// Every key of CFG-2, in its order.
pub const KEYS: [&str; 24] = [
    "language",
    "installation.name",
    "installation.devices",
    "address.kind",
    "address.domain",
    "address.dns_provider",
    "identity.path",
    "identity.issuer",
    "roles.reader.group",
    "roles.author.group",
    "roles.administrator.group",
    "roles.auditor.group",
    "backup.folder",
    "backup.daily_kept",
    "backup.weekly_kept",
    "schedule.quiet_hour",
    "seals.outside_copy",
    "upgrades.security_at_night",
    "exposure.internet",
    "access.token_lifetime_seconds",
    "network.internal_ranges",
    "network.proxy",
    "connections.version_check",
    "mail.server",
];

/// The installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    /// `installation.name`; without it, `ornis-<organization>`, which the first start proposes.
    pub name: Option<InstallationName>,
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
}

/// The identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// `identity.path`.
    pub path: IdentityPath,
    /// `identity.issuer`.
    pub issuer: Option<HttpsAddress>,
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
    /// `mail.server`.
    pub mail_server: Option<MailServer>,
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
    /// `seals.outside_copy`.
    pub outside_copy: Option<OutsideCopy>,
    /// `upgrades.security_at_night`.
    pub security_at_night: bool,
    /// `access.token_lifetime_seconds`.
    pub token_lifetime_seconds: u32,
    /// The network.
    pub network: Network,
}

fn group(text: &str) -> Option<String> {
    let valid = !text.trim().is_empty() && !text.chars().any(char::is_control);
    valid.then(|| text.to_owned())
}

fn folder(text: &str) -> Option<PathBuf> {
    let valid = Path::new(text).is_absolute() && !text.chars().any(char::is_control);
    valid.then(|| text.into())
}

fn ranges(value: &Value) -> Option<Vec<NetworkRange>> {
    let ranges = value.as_array()?.iter();
    ranges.map(|range| NetworkRange::parse(range.as_str()?)).collect()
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
        let mut keys = Keys::read(bytes)?;
        let configuration = Self {
            language: keys.text("language", Language::of_code),
            installation: installation(&mut keys),
            address: address(&mut keys),
            identity: identity(&mut keys),
            roles: RoleGroups {
                reader: keys.text("roles.reader.group", group),
                author: keys.text("roles.author.group", group),
                administrator: keys.text("roles.administrator.group", group),
                auditor: keys.text("roles.auditor.group", group),
            },
            backup: Backup {
                folder: keys.text("backup.folder", folder),
                daily_kept: keys.number("backup.daily_kept", 1, u32::MAX, 7),
                weekly_kept: keys.number("backup.weekly_kept", 0, u32::MAX, 4),
            },
            quiet_hour: keys.text("schedule.quiet_hour", HourOfDay::parse).unwrap_or(QUIET_HOUR),
            outside_copy: keys.text("seals.outside_copy", OutsideCopy::parse),
            security_at_night: keys.flag("upgrades.security_at_night", true),
            token_lifetime_seconds: keys.number("access.token_lifetime_seconds", 60, 300, 300),
            network: network(&mut keys),
        };
        keys.finish()?;
        Ok(configuration)
    }
}

fn installation(keys: &mut Keys) -> Installation {
    Installation {
        name: keys.text("installation.name", InstallationName::parse),
        devices: keys
            .text("installation.devices", Devices::parse)
            .unwrap_or(Devices::ThisComputer),
    }
}

fn address(keys: &mut Keys) -> Address {
    let provider = |text: &str| is_identifier(text).then(|| text.to_owned());
    Address {
        kind: keys
            .text("address.kind", AddressKind::parse)
            .unwrap_or(AddressKind::Internal),
        domain: keys.text("address.domain", Host::name),
        dns_provider: keys.text("address.dns_provider", provider),
    }
}

fn identity(keys: &mut Keys) -> Identity {
    Identity {
        path: keys
            .text("identity.path", IdentityPath::parse)
            .unwrap_or(IdentityPath::Bundled),
        issuer: keys.text("identity.issuer", HttpsAddress::parse),
    }
}

fn network(keys: &mut Keys) -> Network {
    Network {
        internet: keys.flag("exposure.internet", false),
        internal_ranges: keys
            .take("network.internal_ranges", ranges)
            .unwrap_or_else(|| NetworkRange::INTERNAL.to_vec()),
        proxy: keys.text("network.proxy", HttpsAddress::parse),
        version_check: keys.flag("connections.version_check", true),
        mail_server: keys.text("mail.server", MailServer::parse),
    }
}

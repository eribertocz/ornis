//! The names that a person sees in the service manager and on the disk (PRC-5.9).

use ornis_findings::Module;
use serde::{Deserialize, Serialize};
use std::fmt;

/// What owns a folder and a service: a module, the bundled provider or `ornis` itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    /// `ornis` itself.
    Ornis,
    /// The issuing helper (PRC-5.3).
    IssuingHelper,
    /// The backup helper (PRC-5.6), whose folder only the system opens.
    BackupHelper,
    /// The bundled provider.
    Provider,
    /// A module.
    Module(Module),
}

impl Owner {
    /// The name `<module>` of the folders, of the account and of the hold.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ornis => "ornis",
            Self::IssuingHelper => "issuing-helper",
            Self::BackupHelper => "backup-helper",
            Self::Provider => "provider",
            Self::Module(module) => module.as_str(),
        }
    }

    /// The name of its service, which is also that of its account.
    pub fn service(self) -> ServiceName {
        match self {
            Self::Ornis => ServiceName::ornis(),
            other => ServiceName(format!("ornis-{}", other.as_str())),
        }
    }

    /// The name of the service of its command `command`, written as in the sheet.
    pub fn command(self, command: &str) -> ServiceName {
        ServiceName(format!("ornis-{}-{}", self.as_str(), command.replace('_', "-")))
    }
}

/// Why a text is not the name of a service of an installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameError;

impl fmt::Display for NameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not the name of a service of ornis")
    }
}

impl std::error::Error for NameError {}

/// The name of a service of an installation: `ornis`, or `ornis-` and lower-case letters, digits
/// and hyphens. That a name has this form does not say that the installation has the service.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ServiceName(String);

impl ServiceName {
    /// The service of `ornis`.
    pub fn ornis() -> Self {
        Self("ornis".to_owned())
    }

    /// The service of the updater.
    pub fn updater() -> Self {
        Self("ornis-updater".to_owned())
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ServiceName {
    type Error = NameError;

    fn try_from(name: String) -> Result<Self, NameError> {
        let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        let form = name == "ornis" || name.strip_prefix("ornis-").is_some_and(|rest| !rest.is_empty());
        let valid = form && name.len() <= 64 && name.bytes().all(allowed);
        valid.then_some(Self(name)).ok_or(NameError)
    }
}

impl From<ServiceName> for String {
    fn from(name: ServiceName) -> Self {
        name.0
    }
}

impl fmt::Display for ServiceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

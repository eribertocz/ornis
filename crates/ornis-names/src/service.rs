//! The services and their internal names (NET-4.1).

use crate::InstallationName;
use std::fmt;

/// The domain of every internal name (NET-2.1).
pub const LOCAL_DOMAIN: &str = "local";

/// A service with a name of its own (NET-4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Service {
    /// Ceyx: `<installation>.local`.
    Ceyx,
    /// The bundled identity provider: `<installation>-id.local`.
    BundledProvider,
    /// Accipiter: `<installation>-data.local`.
    Accipiter,
    /// Nucifraga: `<installation>-ai.local`.
    Nucifraga,
    /// The console of `ornis`: `<installation>-admin.local`.
    Console,
}

impl Service {
    /// Every service, in the order of the table of NET-4.1.
    pub const ALL: [Self; 5] = [
        Self::Ceyx,
        Self::BundledProvider,
        Self::Accipiter,
        Self::Nucifraga,
        Self::Console,
    ];

    /// The ending added to the installation name, `""` for Ceyx (NET-4.1).
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Ceyx => "",
            Self::BundledProvider => "-id",
            Self::Accipiter => "-data",
            Self::Nucifraga => "-ai",
            Self::Console => "-admin",
        }
    }

    /// Its port in the office and server doors [Default] (NET-4.2).
    pub const fn port(self) -> u16 {
        match self {
            Self::Ceyx => 443,
            Self::BundledProvider => 8443,
            Self::Accipiter => 9443,
            Self::Nucifraga => 10443,
            Self::Console => 7443,
        }
    }

    /// The name of its folders and of the hold (PRC-5.9): that of its module, `provider` or `ornis`.
    pub const fn owner(self) -> &'static str {
        match self {
            Self::Ceyx => "ceyx",
            Self::BundledProvider => "provider",
            Self::Accipiter => "accipiter",
            Self::Nucifraga => "nucifraga",
            Self::Console => "ornis",
        }
    }

    /// The service whose folders and hold are called `owner`.
    pub fn of_owner(owner: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.owner() == owner)
    }
}

/// The port of the root certificate over HTTP (NET-4.5).
pub const ROOT_PORT: u16 = 80;
/// The port of the names, of UDP (RFC 6762).
pub const NAMES_PORT: u16 = 5353;

/// An internal name of NET-4.1, such as `office-id.local`: two labels, the second `local`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ServiceName {
    service: Service,
    label: String,
}

impl ServiceName {
    /// The internal name of `service` under `installation`.
    pub fn new(installation: &InstallationName, service: Service) -> Self {
        Self {
            service,
            label: format!("{installation}{}", service.suffix()),
        }
    }

    /// The internal names of every service under `installation`, in the order of NET-4.1.
    pub fn all(installation: &InstallationName) -> [Self; 5] {
        Service::ALL.map(|service| Self::new(installation, service))
    }

    /// The service this name is for.
    pub const fn service(&self) -> Service {
        self.service
    }

    /// The first label, such as `office-id`.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The whole name, such as `office-id.local`.
    pub fn host(&self) -> String {
        format!("{}.{LOCAL_DOMAIN}", self.label)
    }
}

impl fmt::Display for ServiceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{LOCAL_DOMAIN}", self.label)
    }
}

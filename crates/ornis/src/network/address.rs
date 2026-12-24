//! The address of the installation without a domain (NET-1.2): what the configuration says of it, and its
//! preparation in the order of INS-6.1, step 4.

use crate::network::issuing_call::{self, Ask, Authority, IssuingError};
use crate::updater_call::{Operation, Secret, UpdaterError, ask_for};
use ornis_configuration::{AddressKind, Configuration, Devices};
use ornis_local_call::Caller;
use ornis_module::Owner;
use ornis_names::{InstallationName, NAMES_PORT, ROOT_PORT, Service, ServiceName};
use ornis_random::TaskIdentifier;
use std::net::Ipv4Addr;

/// The address `<installation>.local` and who uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// The label of the installation.
    pub installation: InstallationName,
    /// Whether other devices use it, or only this computer.
    pub is_for_others: bool,
    /// The ranges that the administrator added (NET-5.1).
    pub ranges: Vec<String>,
    /// Whether it is open to the internet (NET-5.2).
    pub is_exposed: bool,
}

/// Why an address was not prepared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddressError {
    /// The issuing helper did not do its part.
    Issuing(IssuingError),
    /// The updater did not do its part.
    Updater(UpdaterError),
}

impl From<IssuingError> for AddressError {
    fn from(error: IssuingError) -> Self {
        Self::Issuing(error)
    }
}

impl From<UpdaterError> for AddressError {
    fn from(error: UpdaterError) -> Self {
        Self::Updater(error)
    }
}

impl Address {
    /// The address of `configuration`; none before it has a name, and with the domain or the certificates of a
    /// customer, which have no local authority.
    pub fn of(configuration: &Configuration) -> Option<Self> {
        let name = configuration.installation.name.as_ref()?;
        let is_for_others = configuration.installation.devices == Devices::OtherDevices;
        (configuration.address.kind == AddressKind::Internal).then_some(())?;
        Some(Self {
            installation: InstallationName::parse(name.as_str()).ok()?,
            is_for_others,
            ranges: configuration
                .network
                .internal_ranges
                .iter()
                .map(ToString::to_string)
                .collect(),
            is_exposed: is_for_others && configuration.network.internet,
        })
    }

    /// Where the services listen (NET-4.3).
    pub const fn listen(&self) -> Ipv4Addr {
        if self.is_for_others {
            Ipv4Addr::UNSPECIFIED
        } else {
            Ipv4Addr::LOCALHOST
        }
    }

    /// The ports that the firewall lets the internal network reach (NET-5.1): none when only this computer
    /// uses the installation, whose services listen on themselves alone. `has_own_responder` says whether the
    /// names need a port too.
    pub fn ports(&self, has_own_responder: bool) -> Vec<u16> {
        if !self.is_for_others {
            return Vec::new();
        }
        let services = Service::ALL.into_iter().map(Service::port).chain([ROOT_PORT]);
        services.chain(has_own_responder.then_some(NAMES_PORT)).collect()
    }

    /// The names of the installation, each with the address `own` of this computer: what the assistant of
    /// NET-2.6 writes in a router, or in a device that does not resolve them.
    pub fn lines(&self, own: Ipv4Addr) -> [String; 5] {
        ServiceName::all(&self.installation).map(|name| format!("{own} {}", name.host()))
    }
}

/// What prepares an address.
pub struct Preparation<'callers> {
    /// The issuing helper.
    pub issuing: &'callers dyn Caller,
    /// The updater.
    pub updater: &'callers dyn Caller,
    /// The modules of the installation.
    pub modules: Vec<String>,
    /// Whether the names are published by the responder of `ornis`.
    pub has_own_responder: bool,
}

impl Preparation<'_> {
    /// Prepare `address` for the task `task`: the authority, then the trust, the firewall and the names of
    /// this computer, and then the leaves. The same again changes nothing, and goes on where a failure
    /// stopped it. With `again`, the authority is made again, as after "back" (INS-6.3).
    pub fn prepare(&self, task: TaskIdentifier, address: &Address, again: bool) -> Result<Authority, AddressError> {
        let installation = address.installation.as_str().to_owned();
        let operation = if again {
            Ask::CreateAgain {
                installation: installation.clone(),
            }
        } else {
            Ask::Create {
                installation: installation.clone(),
            }
        };
        let authority = issuing_call::ask(self.issuing, task, &operation)?.ok_or(IssuingError::Answer)?;
        let operation = Operation::PrepareAddress {
            installation,
            root: Some(authority.root.clone()),
            ranges: address.ranges.clone(),
            ports: address.ports(self.has_own_responder),
            exposed: address.is_exposed,
        };
        ask_for(self.updater, task, &operation)?;
        for module in self.modules.iter().map(String::as_str).chain([Owner::Ornis.as_str()]) {
            // A module that is not installed yet, or without a certificate, has no leaf.
            if Service::of_owner(module).is_some() {
                let operation = Operation::WriteSecret {
                    module: module.to_owned(),
                    secret: Secret::Leaf { again },
                };
                ask_for(self.updater, task, &operation)?;
            }
        }
        Ok(authority)
    }

    /// Undo the preparation of `address` on this computer: its root is not trusted, and its rules and names are
    /// removed (INS-6.3).
    pub fn undo(&self, task: TaskIdentifier, address: &Address) -> Result<(), AddressError> {
        let operation = Operation::PrepareAddress {
            installation: address.installation.as_str().to_owned(),
            root: None,
            ranges: Vec::new(),
            ports: Vec::new(),
            exposed: false,
        };
        ask_for(self.updater, task, &operation)?;
        Ok(())
    }
}

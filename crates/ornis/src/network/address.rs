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
    /// Whether its names are those of a domain or of a company, and not `.local`: then there is no local authority, no
    /// root to serve and no name to publish.
    pub has_domain: bool,
    /// That domain, under which every service has its name (NET-4.1).
    pub domain: Option<ornis_certificates::Address>,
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
        Self::of_any(configuration).filter(|address| !address.has_domain)
    }

    /// The same for an own domain or a certificate of the company alone (NET-3), whose services listen on the same ports
    /// behind the same firewall.
    pub fn of_domain(configuration: &Configuration) -> Option<Self> {
        Self::of_any(configuration).filter(|address| address.has_domain)
    }

    fn of_any(configuration: &Configuration) -> Option<Self> {
        let name = configuration.installation.name.as_ref()?;
        let is_for_others = configuration.installation.devices == Devices::OtherDevices;
        let has_domain = configuration.address.kind != AddressKind::Internal;
        let domain = configuration.address.domain.as_ref().filter(|_| has_domain);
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
            has_domain,
            domain: domain.and_then(|domain| ornis_certificates::Address::parse(&domain.to_string())),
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

    /// The ports that the firewall lets the internal network reach (NET-5.1), that of the names among them, whichever
    /// responder publishes them: none when only this computer uses the installation, whose services listen on themselves
    /// alone.
    pub fn ports(&self) -> Vec<u16> {
        if !self.is_for_others {
            return Vec::new();
        }
        let services = Service::ALL.into_iter().map(Service::port);
        let of_names: &[u16] = if self.has_domain { &[] } else { &[ROOT_PORT, NAMES_PORT] };
        services.chain(of_names.iter().copied()).collect()
    }

    /// What the updater is asked to prepare for it, where the local authority, if there is one, has the root `root`, in PEM.
    pub(crate) fn preparation(&self, root: Option<&str>) -> Operation {
        Operation::PrepareAddress {
            installation: self.installation.as_str().to_owned(),
            root: root.map(str::to_owned),
            ranges: self.ranges.clone(),
            ports: self.ports(),
            exposed: self.is_exposed,
            address: self.domain.as_ref().map(ToString::to_string),
        }
    }

    /// The host of `service` (NET-4.1).
    pub fn host_of(&self, service: Service) -> String {
        let own = self.domain.as_ref().and_then(|domain| domain.name_of(service.owner()));
        own.unwrap_or_else(|| ServiceName::new(&self.installation, service).host())
    }

    /// The names of NET-4.1 that an installation with the services of `owners` uses: what the assistant of NET-2.6 writes
    /// in a router, or in a device that does not resolve them.
    pub fn names(&self, owners: &[String]) -> Vec<String> {
        let is_used = |service: &Service| owners.iter().any(|owner| owner == service.owner());
        let used = Service::ALL.into_iter().filter(is_used);
        used.map(|service| self.host_of(service)).collect()
    }
}

/// An address that was prepared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    /// The authority of the installation.
    pub authority: Authority,
    /// Whether rules that a person wrote refuse the other devices (INS-5.2), where somebody can say it.
    pub refused_by_others: Option<bool>,
}

/// What prepares an address.
pub struct Preparation<'callers> {
    /// The issuing helper.
    pub issuing: &'callers dyn Caller,
    /// The updater.
    pub updater: &'callers dyn Caller,
    /// The modules of the installation.
    pub modules: Vec<String>,
}

impl Preparation<'_> {
    /// Prepare `address` for the task `task`: the authority, then the trust, the firewall and the names of
    /// this computer, and then the leaves. The same again changes nothing, and goes on where a failure
    /// stopped it. With `again`, the authority is made again, as after "back" (INS-6.3).
    pub fn prepare(&self, task: TaskIdentifier, address: &Address, again: bool) -> Result<Prepared, AddressError> {
        let installation = address.installation.as_str().to_owned();
        let operation = if again {
            Ask::CreateAgain { installation }
        } else {
            Ask::Create { installation }
        };
        let authority = issuing_call::ask(self.issuing, task, &operation)?.ok_or(IssuingError::Answer)?;
        let operation = address.preparation(Some(&authority.root));
        let refused_by_others = ask_for(self.updater, task, &operation)?.refused_by_others;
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
        Ok(Prepared {
            authority,
            refused_by_others,
        })
    }
}

/// Undo the preparation of `address` on this computer through `updater`: its root is not trusted, and its rules and
/// names are removed (INS-6.3). Nothing of it may be served any more (NET-5.9): only the watch asks for it.
pub(crate) fn undo(updater: &dyn Caller, task: TaskIdentifier, address: &Address) -> Result<(), AddressError> {
    let operation = Operation::PrepareAddress {
        installation: address.installation.as_str().to_owned(),
        root: None,
        ranges: Vec::new(),
        ports: Vec::new(),
        exposed: false,
        address: None,
    };
    ask_for(updater, task, &operation)?;
    Ok(())
}

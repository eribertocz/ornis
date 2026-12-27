//! The own domain of an installation, made from its configuration and the doors of this computer: its tasks, and the
//! certificates that its watch keeps (NET-3).

use crate::domain::company::{COMPANY_TASK, Company};
use crate::domain::order::Parties;
use crate::domain::orders::Orders;
use crate::domain::permission::{DomainPermission, PERMISSION_TASK};
use crate::domain::public::{PublicCertificates, PublicDoors};
use crate::domain::shown::Shown;
use crate::domain::terms::{TERMS_TASK, Terms};
use crate::domain::told::ToldOfCompany;
use crate::domain::transport::AuthorityWay;
use crate::identity::OwnSecrets;
use crate::run::Parts;
use crate::state::State;
use ornis_acme::AcmeClient;
use ornis_certificates::Address;
use ornis_configuration::{AddressKind, Configuration};
use ornis_module::Owner;
use ornis_task::{Assistant, Parameters};
use std::sync::Arc;

/// The domain of this installation. Its tasks are there without one too: a cut may stop one before the configuration
/// says it.
pub struct OwnDomain {
    /// Its address, when the configuration has one.
    pub address: Option<Address>,
    /// What loads the certificate of a company.
    pub company: Company,
    /// What gives the permission to write in the domain.
    pub permission: DomainPermission,
    /// What accepts the terms of the public authority.
    pub terms: Terms,
    /// What the console shows of the certificates of the public authority.
    pub shown: Shown,
    /// Whether the certificates come from the public authority.
    pub is_public: bool,
    doors: PublicDoors,
    orders: Orders,
}

/// The doors of the public authority of `configuration`; `None` without the office door.
fn doors(configuration: &Configuration, parts: &Parts, state: &State) -> Option<PublicDoors> {
    let (office, network) = (parts.office.as_ref()?, parts.network.as_ref()?);
    let folder = office.layout().secrets(Owner::Ornis);
    let secrets = OwnSecrets::new(&folder, office.updater.clone(), parts.randomness.clone());
    let directory = configuration.address.acme_directory.clone();
    let way = Arc::new(AuthorityWay::new(configuration)?);
    Some(PublicDoors {
        parties: Parties {
            authority: Arc::new(AcmeClient::new(directory.clone(), way, parts.clock.clone())),
            issuing: network.issuing.clone(),
            updater: office.updater.clone(),
            roots: network.trusted.clone(),
            clock: parts.clock.clone(),
            monotonic: parts.monotonic.clone(),
            randomness: parts.randomness.clone(),
        },
        directory,
        secrets: Arc::new(secrets),
        state: state.disk.clone(),
        clock: parts.clock.clone(),
        shown: Shown::default(),
    })
}

impl OwnDomain {
    /// The domain of `configuration`; `None` when this computer has no office door.
    pub fn new(configuration: &Configuration, parts: &Parts, state: &State) -> Option<Self> {
        let doors = doors(configuration, parts, state)?;
        let kind = configuration.address.kind;
        let domain = configuration.address.domain.as_ref();
        let address = domain.filter(|_| kind != AddressKind::Internal);
        let address = address.and_then(|domain| Address::parse(&domain.to_string()));
        let (parties, zone) = (&doors.parties, &parts.zone);
        Some(Self {
            company: Company {
                updater: parties.updater.clone(),
                roots: parts.network.as_ref()?.trusted.clone(),
                clock: parts.clock.clone(),
                zone: zone.clone(),
            },
            permission: DomainPermission {
                issuing: parties.issuing.clone(),
                zone: zone.clone(),
            },
            terms: Terms {
                authority: parties.authority.clone(),
                directory: doors.directory.clone(),
                address: address.clone(),
                secrets: doors.secrets.clone(),
                clock: parts.clock.clone(),
                zone: zone.clone(),
            },
            address,
            shown: doors.shown.clone(),
            is_public: kind == AddressKind::Domain,
            doors,
            orders: state.orders.clone(),
        })
    }

    /// The task `identifier` that a cut stopped, with the `parameters` of its journal, when it is one of the domain.
    pub fn again(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        match identifier {
            COMPANY_TASK => self.company.again(parameters),
            PERMISSION_TASK => self.permission.again(parameters),
            TERMS_TASK => self.terms.again(parameters),
            _ => None,
        }
    }

    /// The certificates of the public authority, for the watch.
    pub fn certificates(&self) -> Option<PublicCertificates> {
        let address = self.address.clone().filter(|_| self.is_public)?;
        Some(PublicCertificates::new(
            self.doors.clone(),
            address,
            self.orders.clone(),
        ))
    }

    /// Which services the last start told of the certificate of a company, for the watch.
    pub fn told(&self) -> ToldOfCompany {
        let monotonic = self.doors.parties.monotonic.clone();
        ToldOfCompany::new(self.doors.state.clone(), self.orders.clone(), monotonic)
    }
}

//! The console of this computer, made from its configuration and its doors.

use super::behind::{Assistance, Behind, READY_WITHIN, Surroundings, Told};
use super::entering::{Bundled, Entrance};
use super::keys::NewKey;
use super::of_company::OfCompany;
use super::pieces::Pieces;
use super::seals::Sealing;
use super::serving::Place;
use super::tasks::Tasks;
use crate::backup::{Backups, RunningBackups};
use crate::disks::SystemDisks;
use crate::identity::{CompanyAdministrators, Following, ProviderElsewhere};
use crate::network::NamesAssistant;
use crate::network::address::Address;
use crate::office::Office;
use crate::run::Parts;
use crate::settings::Settings;
use ornis_access::{Mapping, ProductRole};
use ornis_catalog::{Catalogs, Language};
use ornis_clock::HourOfDay;
use ornis_configuration::Configuration;
use ornis_console::Site;
use ornis_identity::exchange::AnyProvider;
use ornis_module::Owner;
use ornis_names::Service;
use ornis_outbound::{List, Outbound, system_tls};
use ornis_task::Engine;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

/// The groups of the company that `configuration` names; `None` without that of the administrators (ACS-2.3).
fn mapping_of(configuration: &Configuration) -> Option<Mapping> {
    let roles = &configuration.roles;
    let others = [
        (ProductRole::Reader, &roles.reader),
        (ProductRole::Author, &roles.author),
        (ProductRole::Auditor, &roles.auditor),
    ];
    let mapping = Mapping::new(roles.administrator.clone()?);
    let named = others
        .into_iter()
        .filter_map(|(role, group)| Some((role, group.clone()?)));
    Some(named.fold(mapping, |mapping, (role, group)| mapping.with(role, group)))
}

/// Who signs persons in to the console at the address `console`.
fn entrance_of(
    configuration: &Configuration,
    parts: &Parts,
    (following, of_company): (Option<&Following>, Option<&CompanyAdministrators>),
    console: &str,
) -> Option<Box<dyn Entrance>> {
    if let Some(following) = following {
        let (people, way) = (following.people.clone(), following.way.clone());
        return Some(Box::new(Bundled::new(people, way, console, parts.clock.clone())));
    }
    let issuer = configuration.identity.issuer.as_ref()?.as_str().to_owned();
    let client = configuration.identity.console_client.clone()?;
    let tls = system_tls().ok()?;
    let (known, of_proxy) = (configuration.clone(), tls.clone());
    let door = move |others| Outbound::new(&known, List::new(&known, others), of_proxy.clone());
    let new_way = || -> Option<Arc<dyn AnyProvider>> {
        let way = ProviderElsewhere::new(Box::new(door.clone()), tls.clone());
        Some(Arc::new(way.ok()?))
    };
    Some(Box::new(OfCompany::new(
        ((new_way()?, new_way()?), issuer),
        (client, console),
        (mapping_of(configuration)?, of_company?.clone()),
        (parts.clock.clone(), parts.monotonic.clone()),
    )))
}

/// What the program has, once it started, that the console reaches.
pub(crate) struct Started<'a> {
    pub engine: &'a Engine,
    pub following: Option<&'a Following>,
    pub of_company: Option<&'a CompanyAdministrators>,
    /// The backups, and what makes them.
    pub backups: Option<(&'a Backups, &'a RunningBackups)>,
    pub language: Language,
    /// The outside copy of the seals.
    pub seals: Option<Sealing>,
    /// The configuration, and where a change of it is recorded.
    pub settings: Settings,
    /// The assistants that an order runs.
    pub assistance: Assistance,
    /// What the assistant of names knows.
    pub names: Option<NamesAssistant>,
}

/// The name of the organization as a person wrote it, or that of the installation (CFG-2).
fn organization_of(configuration: &Configuration, address: &Address) -> String {
    let written = configuration.installation.organization.clone();
    written.unwrap_or_else(|| address.installation.as_str().to_owned())
}

impl Started<'_> {
    /// Open the console of `configuration`, when the installation has its office door, its address and its provider.
    pub fn open(&self, configuration: &Configuration, parts: &Parts) -> Option<()> {
        let office = parts.office.clone()?;
        let address = Address::of(configuration).or_else(|| Address::of_domain(configuration))?;
        let at = |service: Service| Site::new(&address.host_of(service), service.port());
        let site = at(Service::Console);
        let entrance = entrance_of(configuration, parts, (self.following, self.of_company), &site.origin)?;
        let facts = Told {
            organization: organization_of(configuration, &address),
            dashboards: at(Service::Ceyx).origin,
            console: site.origin.clone(),
            language: self.language,
        };
        let place = Place {
            site,
            at: SocketAddr::new(IpAddr::V4(address.listen()), Service::Console.port()),
            secrets: office.layout().secrets(Owner::Ornis),
        };
        let behind = self.behind(parts, office, (entrance, facts), configuration.quiet_hour)?;
        let (doors, probes) = (behind.doors.clone(), behind.pieces.clone().follow().ok());
        let program = Arc::new(behind);
        parts.console.put(place, (&doors, &parts.monotonic), program, probes);
        Some(())
    }

    fn behind(
        &self,
        parts: &Parts,
        office: Office,
        (entrance, facts): (Box<dyn Entrance>, Told),
        hour: HourOfDay,
    ) -> Option<Behind> {
        let clock = parts.clock.clone();
        let engine = self.engine.clone();
        Some(Behind {
            doors: Surroundings {
                clock: clock.clone(),
                zone: parts.zone.clone(),
                randomness: parts.randomness.clone(),
            },
            facts,
            entrance,
            pieces: Pieces::new(office.services.clone(), parts.console.probe.clone(), clock.clone()),
            issuing: parts.network.as_ref().map(|network| network.issuing.clone()),
            names: self.names.clone(),
            disks: Arc::new(SystemDisks(office.layout().clone())),
            settings: self.settings.clone(),
            assistance: self.assistance.clone(),
            mail: self.following.and_then(Following::mail),
            new_key: NewKey::default(),
            monotonic: parts.monotonic.clone(),
            office,
            tasks: Tasks::new(engine.disk.clone(), clock, parts.console.remembered().0),
            engine,
            backups: self.backups.map(|(backups, _)| backups.clone()),
            maker: self.backups.map(|(_, running)| running.maker()),
            hour,
            desk: parts.console.desk.clone(),
            openings: parts.openings.clone(),
            catalogs: Catalogs::read().ok()?,
            seals: self.seals.clone(),
            patience: READY_WITHIN,
            shown: parts.console.remembered().1,
        })
    }
}

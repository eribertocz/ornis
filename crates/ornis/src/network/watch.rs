//! What `ornis` does for its address while it runs: it follows the names, serves the root, renews the leaves and
//! looks at the ports.

use crate::network::address::{self, Address, AddressError};
use crate::network::assistant::{self, NamesAssistant};
use crate::network::guide::Guide;
use crate::network::issuing_call;
use crate::network::leaves::Leaves;
use crate::network::names::{Follower, Names, NamesThread};
use crate::network::root_file::{RootServer, ServedRoot};
use crate::network::{Change, Look};
use crate::office::Office;
use crate::updater_call::{self, Operation};
use ornis_authority::Certificate;
use ornis_certificates::TrustedRoots;
use ornis_clock::{Clock, Monotonic};
use ornis_local_call::Caller;
use ornis_module::Owner;
use ornis_names::{InstallationName, Interfaces, Publication, Publisher, ROOT_PORT, Service, ServiceName};
use ornis_notices::Cause;
use ornis_ports::Ports;
use ornis_random::{Randomness, TaskIdentifier};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

/// How long no name may be on the network before a notice says it (NET-2.1).
const UNPUBLISHED: Duration = Duration::from_secs(60);

/// What makes the publisher of the names of an installation.
pub type MakePublisher = Arc<dyn Fn(&InstallationName) -> Publisher + Send + Sync>;

/// The doors of the network of this computer, as `ornis` uses them.
#[derive(Clone)]
pub struct NetworkDoors {
    /// The way to the issuing helper.
    pub issuing: Arc<dyn Caller>,
    /// The adapters of the computer.
    pub interfaces: Arc<dyn Interfaces>,
    /// The publisher of the names.
    pub publisher: MakePublisher,
    /// Whether the responder of `ornis` publishes them now, because the system has none (NET-2.1).
    pub has_own_responder: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The ports of the computer.
    pub ports: Arc<dyn Ports>,
    /// Where the root certificate is served: port 80 of NET-4.5.
    pub root: SocketAddr,
    /// The roots that this computer trusts, for the certificates that the installation does not sign (NET-3).
    pub trusted: Arc<dyn TrustedRoots>,
}

impl NetworkDoors {
    /// Where the root certificate is served.
    pub const ROOT: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED), ROOT_PORT);
}

/// The changes of the notices that how the names are asks for.
fn of_names(address: &Address, publication: &Publication) -> Vec<Change> {
    let all = ServiceName::all(&address.installation);
    let solved = |name: &ServiceName| {
        Change::Solved(Cause::NameTaken {
            name: name.host(),
            address: None,
        })
    };
    match publication {
        // Nothing is known: the notices stay.
        Publication::Waiting => Vec::new(),
        Publication::NoAddress => vec![Change::Found(Cause::NoAddress)],
        Publication::On { taken, .. } => {
            let is_taken = |name: &&ServiceName| taken.iter().any(|one| one.name == **name);
            let free = all.iter().filter(|name| !is_taken(name)).map(solved);
            let found = taken.iter().map(|one| {
                Change::Found(Cause::NameTaken {
                    name: one.name.host(),
                    address: one.address.map(|address| address.to_string()),
                })
            });
            std::iter::once(Change::Solved(Cause::NoAddress))
                .chain(free)
                .chain(found)
                .collect()
        }
    }
}

/// The names of what has a certificate in this installation, at most: every module, and the console.
pub(crate) fn owners_of(office: &Office) -> Vec<String> {
    let modules = office.services.modules().into_iter().map(|(name, _)| name);
    modules.chain([Owner::Ornis.as_str().to_owned()]).collect()
}

/// The ports that another program took from the services `owners`, and from the page of the `root` (INS-5.6).
pub(crate) fn ports_taken(ports: &dyn Ports, owners: &[String], root: Option<u16>) -> Vec<Change> {
    let is_installed = |service: &Service| owners.iter().any(|owner| owner == service.owner());
    let services = Service::ALL.into_iter().filter(is_installed);
    let look = |port: u16| {
        let cause = |program| Cause::PortTaken { port, program };
        // Ports that cannot be read say nothing.
        Some(match ports.holder(port).ok()? {
            Some(holder) if !holder.is_own => Change::Found(cause(holder.name)),
            _ => Change::Solved(cause(None)),
        })
    };
    services.map(Service::port).chain(root).filter_map(look).collect()
}

/// The watch between two looks.
pub struct NetworkWatch {
    address: Address,
    office: Office,
    doors: NetworkDoors,
    clock: Arc<dyn Clock + Send + Sync>,
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    leaves: Leaves,
    root: ServedRoot,
    /// Operation 4 as it ended: without it nothing is served nor published (NET-5.9).
    prepared: Option<Operation>,
    /// Whether the names were given to the responder of `ornis`.
    by_own_responder: bool,
    server: Option<RootServer>,
    names: Option<NamesThread>,
    /// Since when no name is on the network.
    unpublished: Option<Duration>,
    is_undone: bool,
    /// What the assistant of names knows, when somebody may open it.
    assistant: Option<NamesAssistant>,
}

impl NetworkWatch {
    /// The watch of `address`, which finds everything through `office` and `doors`.
    pub fn new(
        address: Address,
        office: Office,
        doors: NetworkDoors,
        clock: Arc<dyn Clock + Send + Sync>,
        monotonic: Arc<dyn Monotonic + Send + Sync>,
        randomness: Arc<dyn Randomness + Send + Sync>,
    ) -> Self {
        Self {
            address,
            office,
            doors,
            clock,
            monotonic,
            randomness,
            leaves: Leaves::default(),
            root: ServedRoot::default(),
            prepared: None,
            by_own_responder: false,
            server: None,
            names: None,
            unpublished: None,
            is_undone: false,
            assistant: None,
        }
    }

    /// The same, which tells `assistant` each device that arrives, and watches the address that it showed (NET-2.6).
    #[must_use]
    pub fn with(mut self, assistant: NamesAssistant) -> Self {
        let told = assistant.clone();
        self.root = self.root.telling(move || told.arrive());
        self.assistant = Some(assistant);
        self
    }

    /// The same, with `guide` beside the root (NET-4.5).
    #[must_use]
    pub fn guided_by(mut self, guide: Arc<Guide>) -> Self {
        self.root = self.root.guided_by(guide);
        self
    }

    /// The change of the notice that the assistant asks for. Without other devices there is no assistant, nor its notice.
    fn of_the_assistant(&self) -> Option<Change> {
        let assistant = self.assistant.as_ref()?;
        if self.address.is_for_others {
            return assistant.look();
        }
        Some(Change::Solved(assistant::cause(Ipv4Addr::UNSPECIFIED)))
    }

    /// Where the root certificate is served now, if it is.
    pub fn root_at(&self) -> Option<SocketAddr> {
        self.server.as_ref().map(RootServer::address)
    }

    /// The root of the installation, once its address was prepared. An answer that does not come leaves things
    /// as they were.
    fn authority(&self) -> Result<Option<Certificate>, ()> {
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| ())?;
        let found =
            issuing_call::ask(self.doors.issuing.as_ref(), task, &issuing_call::Ask::Describe {}).map_err(|_| ())?;
        let own = found.filter(|found| found.installation == self.address.installation.as_str());
        own.map(|own| Certificate::from_pem(&own.root).map_err(|_| ()))
            .transpose()
    }

    /// Remove the names from the network and close port 80.
    fn close(&mut self) {
        (self.names, self.server) = (None, None);
        self.root.set(&[]);
    }

    /// Have the rules of the firewall for `root` in force, the refusal of everybody else among them, or none when only
    /// this computer uses the installation. The same again changes nothing, so that it is also asked after each start: a
    /// cut may have stopped it.
    fn prepare(&mut self, root: &Certificate) -> Option<()> {
        let wanted = self.address.preparation(Some(root.pem()));
        if self.prepared.as_ref() != Some(&wanted) {
            // Until it ended nothing says which rules there are.
            self.prepared = None;
            let task = TaskIdentifier::draw(self.randomness.as_ref()).ok()?;
            updater_call::ask(self.office.updater.as_ref(), task, &wanted).ok()?;
            self.prepared = Some(wanted);
        }
        Some(())
    }

    /// Publish the names and serve `root` while other devices use the installation, once its address is prepared; a
    /// failure closes both until the next look.
    fn follow(&mut self, root: Option<&Certificate>) {
        let root = root.filter(|root| self.prepare(root).is_some());
        let Some(root) = root.filter(|_| self.address.is_for_others) else {
            self.close();
            return;
        };
        self.root.set(root.der());
        if self.server.is_none() {
            // A port that another program has is tried again at the next look, and its notice says it.
            self.server = RootServer::start(self.doors.root, self.root.clone()).ok();
        }
        let by_own_responder = (self.doors.has_own_responder)();
        if self.by_own_responder != by_own_responder {
            // The responder of the system came or went: the names go to the other.
            (self.names, self.by_own_responder) = (None, by_own_responder);
        }
        if self.names.is_none() {
            let publisher = (self.doors.publisher)(&self.address.installation);
            let interfaces = Arc::clone(&self.doors.interfaces);
            self.names = NamesThread::start(Follower::new(interfaces, publisher, Arc::clone(&self.monotonic))).ok();
        }
    }

    /// Undo the address (INS-6.3), for the task `task`: the names and port 80 go before the rules that refuse
    /// everybody else (NET-5.9). Nothing opens them again; when the updater fails, it can be asked once more.
    pub fn undo(&mut self, task: TaskIdentifier) -> Result<(), AddressError> {
        self.is_undone = true;
        self.close();
        address::undo(self.office.updater.as_ref(), task, &self.address)
    }

    /// The changes of the notices that the names ask for.
    fn of_publication(&mut self) -> Vec<Change> {
        let Names { publication, public } = self.names.as_ref().map(NamesThread::names).unwrap_or_default();
        let mut changes = of_names(&self.address, &publication);
        if publication != Publication::Waiting {
            let address = public.map(|address| address.to_string());
            let cause = |address| Cause::PublicAddress { address };
            changes.push(address.map_or_else(
                || Change::Solved(cause(String::new())),
                |address| Change::Found(cause(address)),
            ));
        }
        // Without an address, another notice says what to do.
        let is_well = match publication {
            Publication::NoAddress => true,
            Publication::On { published, .. } => published > 0,
            Publication::Waiting => !self.address.is_for_others,
        };
        let now = self.monotonic.elapsed();
        if is_well {
            self.unpublished = None;
            changes.push(Change::Solved(Cause::NamesNotPublished));
        } else if now.saturating_sub(*self.unpublished.get_or_insert(now)) >= UNPUBLISHED {
            changes.push(Change::Found(Cause::NamesNotPublished));
        }
        changes
    }

    /// Look once: the notices that change.
    pub fn look(&mut self) -> Vec<Change> {
        if self.is_undone {
            return Vec::new();
        }
        let Ok(root) = self.authority() else {
            return self.of_publication();
        };
        self.follow(root.as_ref());
        if root.is_none() {
            // The first start did not prepare the address yet.
            return Vec::new();
        }
        let owners = owners_of(&self.office);
        let root = self.address.is_for_others.then_some(ROOT_PORT);
        let mut changes = ports_taken(self.doors.ports.as_ref(), &owners, root);
        let randomness = Arc::clone(&self.randomness);
        let mut task = || TaskIdentifier::draw(randomness.as_ref()).ok();
        let (updater, now) = (Arc::clone(&self.office.updater), self.clock.now());
        let installation = &self.address.installation;
        changes.extend(
            self.leaves
                .look(updater.as_ref(), &mut task, installation, &owners, now),
        );
        changes.extend(self.of_publication());
        changes.extend(self.of_the_assistant());
        // The proof of INS-5.5: once a device arrived, nobody waits for it any more.
        changes.extend(self.root.has_arrived().then_some(Change::Solved(Cause::NoDevice)));
        changes
    }
}

impl Look for NetworkWatch {
    fn look(&mut self) -> Vec<Change> {
        Self::look(self)
    }

    fn undo(&mut self, task: TaskIdentifier) -> Result<(), AddressError> {
        Self::undo(self, task)
    }
}

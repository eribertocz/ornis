//! The people and the bundled provider of an installation of the office door, joined while `ornis` runs.

use crate::identity::connection::client_identifiers;
use crate::identity::provider_way::ProviderOfThisComputer;
use crate::identity::{
    Codes, OfficeProvider, OwnSecrets, PeopleAssistants, PeopleFile, PeopleService, PeopleWatch, ProviderAddress,
    ProviderRun, Shared, client_secret,
};
use crate::network::Change;
use crate::network::address::Address;
use crate::network::issuing_call::{self, Ask};
use crate::office::Office;
use ornis_authority::Certificate;
use ornis_clock::{Clock, Monotonic};
use ornis_compatibility::Table;
use ornis_configuration::{Configuration, Host, IdentityPath};
use ornis_durable::{Disk, DocumentError};
use ornis_findings::Version;
use ornis_identity::exchange::{Answer, LocalProvider, NoAnswer, Request};
use ornis_identity::{PocketId, Way};
use ornis_local_call::Caller;
use ornis_module::{Installation, Owner};
use ornis_names::{Service, ServiceName};
use ornis_one_time_link::Links;
use ornis_outbound::{Endpoint, List, OtherHosts, Outbound, system_tls, tls_of_roots};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_schedule::ASK_AGAIN;
use ornis_services::DiskRows;
use ornis_task::Engine;
use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often the instant at which the provider answered is written (IDP-4.7).
const ANSWERED_WITHIN: Duration = Duration::from_secs(600);

/// Why the people cannot be read: the file that says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityError {
    /// The disk failed.
    Unusable,
    /// This file is damaged, or of a version that this program does not know.
    Unknown(&'static str),
}

/// Where everything of the people is found.
pub struct Places {
    /// The configuration.
    pub configuration: Configuration,
    /// The office door.
    pub office: Office,
    /// The way to the issuing helper, which has the root that the provider proves itself with.
    pub issuing: Arc<dyn Caller>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The monotonic clock.
    pub monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// The source of randomness.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The state folder.
    pub state: Arc<dyn Disk>,
}

/// The people and the provider of one installation.
pub struct Installed {
    /// The people.
    pub people: Arc<PeopleService>,
    /// The provider as a service.
    pub run: Arc<ProviderRun>,
    watch: PeopleWatch,
    randomness: Arc<dyn Randomness + Send + Sync>,
}

/// The bundled provider, whose authority may not be made yet when `ornis` starts, and may be made again.
struct Reached {
    outbound: Arc<Outbound>,
    server: Endpoint,
    issuing: Arc<dyn Caller>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    known: Mutex<Option<Arc<ProviderOfThisComputer>>>,
}

impl Reached {
    /// The provider, that proves itself with the root of the installation.
    fn provider(&self) -> Option<Arc<ProviderOfThisComputer>> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.is_none() {
            let task = TaskIdentifier::draw(self.randomness.as_ref()).ok()?;
            let authority = issuing_call::ask(self.issuing.as_ref(), task, &Ask::Describe {}).ok()??;
            let root = Certificate::from_pem(&authority.root).ok()?;
            let tls = tls_of_roots(&[root.der().to_vec()]).ok()?;
            let at = Endpoint {
                host: Host::Address(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                port: self.server.port,
            };
            let provider = ProviderOfThisComputer::new(self.outbound.clone(), at, self.server.clone(), tls);
            *known = Some(Arc::new(provider.ok()?));
        }
        known.clone()
    }
}

impl LocalProvider for Reached {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        let provider = self.provider().ok_or(NoAnswer::Silent)?;
        let answered = provider.exchange(request);
        if answered.is_err() {
            // The authority may be another one by now: it is asked again.
            *self.known.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        answered
    }
}

/// The door of the outbound connections, which reaches the provider of this computer and nothing else.
fn outbound(configuration: &Configuration, port: u16) -> Option<Arc<Outbound>> {
    let own = Endpoint {
        host: Host::Address(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        port,
    };
    let other = OtherHosts {
        identity_provider: vec![own],
        ..OtherHosts::default()
    };
    let list = List::new(configuration, other);
    Some(Arc::new(Outbound::new(configuration, list, system_tls().ok()?)))
}

fn of_document(file: &'static str) -> impl Fn(DocumentError) -> IdentityError {
    move |error| match error {
        DocumentError::Disk(_) => IdentityError::Unusable,
        DocumentError::Format => IdentityError::Unknown(file),
    }
}

impl Places {
    /// What the people and their tasks share, with the service of the provider; `None` when this installation
    /// does not use the bundled one (IDP-1.1), or has no name yet.
    fn shared(&self) -> Result<Option<(Shared, Arc<ProviderRun>)>, IdentityError> {
        let address = Address::of(&self.configuration);
        let address = address.filter(|_| self.configuration.identity.path == IdentityPath::Bundled);
        let Some(address) = address else { return Ok(None) };
        let name = ServiceName::new(&address.installation, Service::BundledProvider).host();
        let port = Service::BundledProvider.port();
        let issuer = format!("https://{name}:{port}");
        let (Some(host), Some(outbound)) = (Host::parse(&name), outbound(&self.configuration, port)) else {
            return Ok(None);
        };
        let way: Arc<dyn LocalProvider> = Arc::new(Reached {
            outbound,
            server: Endpoint { host, port },
            issuing: self.issuing.clone(),
            randomness: self.randomness.clone(),
            known: Mutex::default(),
        });
        let layout = self.office.layout();
        let updater = self.office.updater.clone();
        let secrets = OwnSecrets::new(&layout.secrets(Owner::Ornis), updater, self.randomness.clone());
        let secrets: Arc<dyn Disk> = Arc::new(secrets);
        // Without its secret `ornis` asks the provider for nothing: it was never prepared.
        let folder = secrets.clone();
        let secret = Box::new(move || client_secret(folder.as_ref()).ok().flatten());
        let provider = PocketId::with(Way::new(way.clone(), issuer.clone()), secret, self.monotonic.clone());
        let shared = Shared {
            file: PeopleFile::open(self.state.clone(), &issuer).map_err(of_document(ornis_access::PEOPLE_FILE))?,
            codes: Arc::new(Mutex::new(
                Codes::open(secrets).map_err(of_document(crate::identity::CODES_FILE))?,
            )),
            provider: Arc::new(provider),
            clock: self.clock.clone(),
        };
        let address = ProviderAddress {
            issuer,
            port,
            listens_on: address.listen(),
            notified: notified(&self.office),
            has_own_authority: true,
        };
        let host = Arc::new(OfficeProvider::new(self.office.clone()));
        let run = ProviderRun::new(host, way, self.randomness.clone(), layout.clone(), address);
        Ok(Some((shared, Arc::new(run))))
    }

    /// The same, whose tasks `engine` runs.
    fn installed(&self, engine: Engine, (shared, run): (Shared, Arc<ProviderRun>)) -> Result<Installed, IdentityError> {
        let (clock, monotonic, randomness) = (self.clock.clone(), self.monotonic.clone(), self.randomness.clone());
        let links = Links::open(self.state.clone(), clock, monotonic.clone(), randomness.clone());
        let links = links.map_err(of_document(ornis_one_time_link::LINKS_FILE))?;
        let people = Arc::new(PeopleService::new(shared, links, engine, randomness.clone()));
        let rows = DiskRows::new(self.office.layout().clone());
        let sheets = rows.current_sheets().unwrap_or_default();
        let table = rows.current_table().ok().and_then(|bytes| Table::read(&bytes).ok());
        let version = Version::parse(env!("CARGO_PKG_VERSION"));
        let row = version.and_then(|version| table.as_ref()?.row(&version));
        let installation = Installation::new(self.office.layout().clone(), sheets, 1);
        let watch = PeopleWatch::new(people.clone(), monotonic, client_identifiers(&installation, row));
        Ok(Installed {
            people,
            run,
            watch,
            randomness,
        })
    }
}

/// The people as the disk has them, before the tasks that a cut left are settled.
#[derive(Default)]
pub struct Opened(Option<(Places, Shared, Arc<ProviderRun>)>);

impl Opened {
    /// The people of `places`; nobody without an office door, or with another provider than the bundled one.
    pub fn open(places: Option<Places>) -> Result<Self, IdentityError> {
        let Some(places) = places else {
            return Ok(Self::default());
        };
        let shared = places.shared()?;
        Ok(Self(shared.map(|(shared, run)| (places, shared, run))))
    }

    /// The assistants of the people, which build again a task that a cut left.
    pub fn assistants(&self) -> Option<PeopleAssistants> {
        let (_, shared, _) = self.0.as_ref()?;
        Some(PeopleAssistants(shared.clone()))
    }

    /// Follow the people and their provider from now on, with the tasks that `engine` runs. Without a thread
    /// nobody follows them, and the services go on.
    pub fn start(self, engine: &Engine) -> Result<Option<Following>, IdentityError> {
        let Some((places, shared, run)) = self.0 else {
            return Ok(None);
        };
        Ok(places.installed(engine.clone(), (shared, run))?.start().ok())
    }
}

/// The hosts that the provider tells when a session ends, as the last preparation left them.
fn notified(office: &Office) -> BTreeSet<String> {
    use crate::identity::ProviderHost;
    let settings = OfficeProvider::new(office.clone()).settings().unwrap_or_default();
    let hosts = settings.get("OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT");
    let hosts = hosts.filter(|hosts| *hosts != "none").map(|hosts| hosts.split(','));
    hosts.into_iter().flatten().map(str::to_owned).collect()
}

impl Installed {
    /// Look once at the provider and at the people: the notices that change.
    pub fn look(&mut self) -> Vec<Change> {
        let Ok(task) = TaskIdentifier::draw(self.randomness.as_ref()) else {
            return Vec::new();
        };
        // One that does not answer is said by the watch of the services (PRC-2.6).
        if self.run.look(task) == Ok(true) {
            let shared = self.people.shared();
            let now = shared.clock.now();
            // On a full disk it is written later.
            let _written = shared
                .file
                .change(|people| people.provider_answered(now, ANSWERED_WITHIN));
        }
        self.watch.look()
    }

    /// Look every minute in a thread of its own, for as long as the result is kept.
    pub fn start(mut self) -> std::io::Result<Following> {
        let (changes, received) = channel();
        let (alive, ended) = channel::<()>();
        let people = self.people.clone();
        let go_on = move || {
            while changes.send(self.look()).is_ok() {
                if ended.recv_timeout(ASK_AGAIN) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        };
        std::thread::Builder::new().name("people".to_owned()).spawn(go_on)?;
        Ok(Following {
            people,
            changes: received,
            _alive: alive,
        })
    }
}

/// The people while `ornis` runs. When it is dropped its thread ends, without a wait for a provider that is slow.
pub struct Following {
    /// The people.
    pub people: Arc<PeopleService>,
    changes: Receiver<Vec<Change>>,
    _alive: Sender<()>,
}

impl Following {
    /// The changes of the notices since the last time.
    pub fn changes(&self) -> impl Iterator<Item = Change> {
        self.changes.try_iter().flatten()
    }
}

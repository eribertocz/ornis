//! The people and the bundled provider of an installation of the office door, joined while `ornis` runs.

use crate::identity::connection::clients_of;
use crate::identity::provider_way::Reached;
use crate::identity::{
    Codes, MakePreparation, OfficeProvider, Outbox, OwnSecrets, PeopleAssistants, PeopleFile, PeopleService,
    PeopleWatch, ProviderAddress, ProviderRun, Shared, client_secret, letters, tell,
};
use crate::mail_way::{MailWay, mail_of};
use crate::network::Change;
use crate::network::address::Address;
use crate::office::Office;
use crate::restore::Reopened;
use crate::rotation::{ProviderKeys, client_places};
use ornis_access::Clients;
use ornis_catalog::Catalog;
use ornis_clock::{Clock, Monotonic, Zone};
use ornis_compatibility::{Row, Table};
use ornis_configuration::{Configuration, Host, IdentityPath};
use ornis_durable::{Disk, DocumentError, SystemDisk};
use ornis_findings::Version;
use ornis_identity::exchange::LocalProvider;
use ornis_identity::{PocketId, PocketIdPreparation, Preparation, Way};
use ornis_local_call::Caller;
use ornis_mail::Addresses;
use ornis_module::{Installation, Owner};
use ornis_names::{Service, ServiceName};
use ornis_notices::{Board, Letter, Mail, Person};
use ornis_one_time_link::Links;
use ornis_outbound::{Endpoint, List, OtherHosts, Outbound, system_tls};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::Record;
use ornis_services::DiskRows;
use ornis_task::Engine;
use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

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

/// What the people and their tasks share, the provider as a service and in a preparation, and the way to it.
type Provided = (Shared, Arc<ProviderRun>, MakePreparation, Arc<dyn LocalProvider>);

/// The mails of the people that wait, and the way of each one, when a mail server is configured.
#[derive(Clone)]
struct Mails {
    waiting: Sender<Vec<(Person, Letter)>>,
    way: Arc<dyn Mail>,
}

/// The people and the provider of one installation.
pub struct Installed {
    /// The people.
    pub people: Arc<PeopleService>,
    /// The provider as a service.
    pub run: Arc<ProviderRun>,
    /// The provider in a preparation, with the key of the run.
    preparation: MakePreparation,
    /// The way to the provider, through which the console signs persons in.
    way: Arc<dyn LocalProvider>,
    /// Whether its page of the first administrator still has to be closed.
    must_close: bool,
    watch: PeopleWatch,
    mails: Option<Mails>,
    randomness: Arc<dyn Randomness + Send + Sync>,
}

/// The door of the outbound connections of `configuration`, which also reaches the provider of this computer at `port`.
fn outbound(configuration: &Configuration, port: Option<u16>) -> Option<Arc<Outbound>> {
    let own = port.map(|port| Endpoint {
        host: Host::Address(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        port,
    });
    let other = OtherHosts {
        identity_provider: own.into_iter().collect(),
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
    /// A new way to the bundled provider `host`, which answers one question at a time.
    fn way(&self, outbound: Arc<Outbound>, host: Host, port: u16) -> Arc<dyn LocalProvider> {
        let (issuing, randomness) = (self.issuing.clone(), self.randomness.clone());
        Arc::new(Reached::new(outbound, Endpoint { host, port }, issuing, randomness))
    }

    /// What the people and their tasks share, with the service of the provider; `None` when this installation
    /// does not use the bundled one (IDP-1.1), or has no name yet.
    fn shared(&self) -> Result<Option<Provided>, IdentityError> {
        let address = Address::of(&self.configuration);
        let address = address.filter(|_| self.configuration.identity.path == IdentityPath::Bundled);
        let Some(address) = address else { return Ok(None) };
        let name = ServiceName::new(&address.installation, Service::BundledProvider).host();
        let port = Service::BundledProvider.port();
        let issuer = format!("https://{name}:{port}");
        let (Some(host), Some(outbound)) = (Host::parse(&name), outbound(&self.configuration, Some(port))) else {
            return Ok(None);
        };
        // Those who sign in have a way of their own: whoever does it slowly holds no question about a role.
        let [way, of_sign_ins] = [(); 2].map(|()| self.way(outbound.clone(), host.clone(), port));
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
            clients: Arc::new(self.clients()),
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
        let (issuer, prepared) = (address.issuer.clone(), way.clone());
        let run = ProviderRun::new(host, way.clone(), self.randomness.clone(), layout.clone(), address);
        let preparation = Arc::new(move |key| {
            Box::new(PocketIdPreparation::new(Way::new(prepared.clone(), &issuer), key)) as Box<dyn Preparation>
        });
        Ok(Some((shared, Arc::new(run), preparation, of_sign_ins)))
    }

    /// What `read` says of the installed row.
    fn of_row<T>(&self, read: impl FnOnce(&Installation, Option<&Row>) -> T) -> T {
        let rows = DiskRows::new(self.office.layout().clone());
        let sheets = rows.current_sheets().unwrap_or_default();
        let table = rows.current_table().ok().and_then(|bytes| Table::read(&bytes).ok());
        let version = Version::parse(env!("CARGO_PKG_VERSION"));
        let row = version.and_then(|version| table.as_ref()?.row(&version));
        read(&Installation::new(self.office.layout().clone(), sheets, 1), row)
    }

    /// The clients of the installed row.
    fn clients(&self) -> Clients {
        self.of_row(clients_of)
    }

    /// The keys of the provider, for a rotation.
    fn keys(&self, (shared, run, preparation, _): &Provided) -> ProviderKeys {
        let updater = self.office.updater.clone();
        let folder = self.office.layout().secrets(Owner::Ornis);
        ProviderKeys {
            run: run.clone(),
            preparation: preparation.clone(),
            provider: shared.provider.clone(),
            secrets: Arc::new(OwnSecrets::new(&folder, updater.clone(), self.randomness.clone())),
            updater,
            randomness: self.randomness.clone(),
            clients: self.of_row(client_places),
            key: Mutex::default(),
        }
    }

    /// The mails to `people`. Without a server nobody receives one, and the console shows the last entries (NTC-1.1).
    fn mails(&self, people: &Arc<PeopleService>) -> Option<Mails> {
        let people = people.clone();
        let addresses: Addresses = Arc::new(move |person| people.address_of(&person.subject));
        let folder = self.office.layout().secrets(Owner::Ornis);
        let (outbound, tls) = (outbound(&self.configuration, None)?, system_tls().ok()?);
        let way = |server: &_| Arc::new(MailWay::new(outbound, server, tls)) as Arc<dyn ornis_mail::Way>;
        let secrets = SystemDisk::new(&folder);
        let mail = mail_of(&self.configuration, &secrets, way, addresses, self.clock.clone())?;
        let way: Arc<dyn Mail> = Arc::new(mail);
        let waiting = Outbox::new(way.clone()).start().ok()?;
        Some(Mails { waiting, way })
    }

    /// The people of `shared`, whose tasks `engine` runs.
    fn service(&self, engine: Engine, shared: Shared) -> Result<Arc<PeopleService>, IdentityError> {
        let (clock, monotonic, randomness) = (self.clock.clone(), self.monotonic.clone(), self.randomness.clone());
        let links = Links::open(self.state.clone(), clock, monotonic, randomness.clone());
        let links = links.map_err(of_document(ornis_one_time_link::LINKS_FILE))?;
        Ok(Arc::new(PeopleService::new(shared, links, engine, randomness)))
    }

    /// The same, whose tasks `engine` runs.
    fn installed(&self, engine: Engine, (shared, run, preparation, way): Provided) -> Result<Installed, IdentityError> {
        let randomness = self.randomness.clone();
        let people = self.service(engine, shared)?;
        let watch = PeopleWatch::new(people.clone(), self.monotonic.clone());
        let mails = self.mails(&people);
        Ok(Installed {
            people,
            // A cut left it in a preparation that no task goes on with: only this computer reaches it.
            must_close: run.is_in_preparation(),
            run,
            preparation,
            way,
            watch,
            mails,
            randomness,
        })
    }
}

/// The people as the disk has them, before the tasks that a cut left are settled.
#[derive(Default)]
pub struct Opened(Option<(Places, Provided)>);

impl Opened {
    /// The people of `places`; nobody without an office door, or with another provider than the bundled one.
    pub fn open(places: Option<Places>) -> Result<Self, IdentityError> {
        let Some(places) = places else {
            return Ok(Self::default());
        };
        let shared = places.shared()?;
        Ok(Self(shared.map(|provided| (places, provided))))
    }

    /// The keys of the bundled provider, when this installation uses it.
    pub fn provider_keys(&self) -> Option<Arc<ProviderKeys>> {
        let (places, provided) = self.0.as_ref()?;
        Some(Arc::new(places.keys(provided)))
    }

    /// The assistants of the people, which build again a task that a cut left.
    pub fn assistants(&self) -> Option<PeopleAssistants> {
        let (_, (shared, ..)) = self.0.as_ref()?;
        Some(PeopleAssistants(shared.clone()))
    }

    /// The people and the keys of their provider, for a restore whose tasks `engine` runs: nobody follows them.
    pub fn for_a_restore(self, engine: &Engine) -> Result<Option<Reopened>, IdentityError> {
        let Some((places, provided)) = self.0 else {
            return Ok(None);
        };
        let keys = Arc::new(places.keys(&provided));
        let people = places.service(engine.clone(), provided.0)?;
        Ok(Some(Reopened { people, keys }))
    }

    /// Follow the people and their provider from now on, with the tasks that `engine` runs. Without a thread
    /// nobody follows them, and the services go on.
    pub fn start(self, engine: &Engine) -> Result<Option<Following>, IdentityError> {
        let Some((places, provided)) = self.0 else {
            return Ok(None);
        };
        Ok(places.installed(engine.clone(), provided)?.start().ok())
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
        if self.keep_closed(task) && self.run.look(task) == Ok(true) {
            // Asked at each start and every minute: it is stopped at once, before anything else is asked of it.
            let is_closed = self.people.shared().provider.is_closed();
            self.must_close = is_closed == Ok(false);
            if !self.keep_closed(task) {
                return self.watch.look();
            }
            let shared = self.people.shared();
            let now = shared.clock.now();
            // On a full disk it is written later.
            let _written = shared
                .file
                .change(|people| people.provider_answered(now, ANSWERED_WITHIN));
        }
        self.watch.look()
    }

    /// Close the page of the first administrator when it has to be (IDP-4.10); whether nothing is left to close. Until then
    /// the provider answers nobody, and it is tried again at each look.
    fn keep_closed(&mut self, task: TaskIdentifier) -> bool {
        if self.must_close {
            let preparation = self.preparation.clone();
            let closed = self.run.close(task, &move |key| preparation(key).close());
            self.must_close = closed.is_err();
        }
        !self.must_close
    }

    /// Look every minute in a thread of its own, for as long as the result is kept.
    pub fn start(mut self) -> std::io::Result<Following> {
        let (changes, received) = channel();
        let (alive, ended) = channel::<()>();
        let (people, mails, way) = (self.people.clone(), self.mails.take(), self.way.clone());
        let go_on = move || {
            while changes.send(self.look()).is_ok() {
                if ended.recv_timeout(self.watch.next_look()) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("people".to_owned()).spawn(go_on)?;
        Ok(Following {
            people,
            way,
            mails,
            changes: received,
            alive,
            thread,
        })
    }
}

/// The people while `ornis` runs. When it is dropped its thread ends, without a wait for a provider that is slow.
pub struct Following {
    /// The people.
    pub people: Arc<PeopleService>,
    /// The way to their provider.
    pub way: Arc<dyn LocalProvider>,
    mails: Option<Mails>,
    changes: Receiver<Vec<Change>>,
    alive: Sender<()>,
    thread: JoinHandle<()>,
}

impl Following {
    /// End it, and wait until it has nothing of the people in its memory any more.
    pub fn end(self) {
        drop((self.alive, self.changes));
        let _ended = self.thread.join();
    }

    /// Tell what `record` has since the last time: in `board`, and by mail with the words of `catalog`
    /// (ACS-3.7, IDP-4.11).
    pub fn tell(&self, board: &mut Board, record: &Mutex<Record>, now: SystemTime, (catalog, zone): (&Catalog, &Zone)) {
        let people = self.people.people();
        let done = tell(board, record, &people, now);
        if let Some(mails) = &self.mails {
            let letters = done.iter().flat_map(|done| letters(done, &people, catalog, zone));
            // Its thread goes on for as long as this one.
            let _received = mails.waiting.send(letters.collect());
        }
    }

    /// What sends a mail to one of them now, when a mail server is configured.
    pub fn mail(&self) -> Option<Arc<dyn Mail>> {
        self.mails.as_ref().map(|mails| mails.way.clone())
    }

    /// The changes of the notices since the last time.
    pub fn changes(&self) -> impl Iterator<Item = Change> {
        self.changes.try_iter().flatten()
    }
}

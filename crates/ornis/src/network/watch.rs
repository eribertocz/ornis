//! What `ornis` does for its address while it runs: it follows the names, serves the root, renews the leaves and
//! looks at the ports. It works in a thread of its own, because the updater may take long to answer; the
//! notices that change come to the rest of `ornis` as a list.

use crate::network::address::Address;
use crate::network::issuing_call::{self, Ask};
use crate::network::leaves::Leaves;
use crate::network::names::{Follower, NamesThread};
use crate::network::root_file::{self, ServedRoot};
use crate::office::Office;
use ornis_authority::Certificate;
use ornis_clock::{Clock, Monotonic};
use ornis_local_call::Caller;
use ornis_module::Owner;
use ornis_names::{InstallationName, Interfaces, Publication, Publisher, ROOT_PORT, Service, ServiceName};
use ornis_notices::{Board, Cause};
use ornis_ports::Ports;
use ornis_random::{Randomness, TaskIdentifier};
use ornis_schedule::ASK_AGAIN;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::SystemTime;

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
    /// The ports of the computer.
    pub ports: Arc<dyn Ports>,
    /// Where the root certificate is served: port 80 of NET-4.5.
    pub root: SocketAddr,
}

impl NetworkDoors {
    /// Where the root certificate is served.
    pub const ROOT: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED), ROOT_PORT);
}

/// A notice that changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Its cause is there.
    Found(Cause),
    /// Its cause is solved.
    Solved(Cause),
}

impl Change {
    /// Change `board`.
    pub fn apply(self, board: &mut Board, now: SystemTime) {
        match self {
            Self::Found(cause) => board.found(cause, now),
            Self::Solved(cause) => board.solved(&cause),
        }
    }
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
        Publication::Waiting | Publication::Failed => Vec::new(),
        Publication::NoAddress => vec![Change::Found(Cause::NoAddress)],
        Publication::Published(_) => std::iter::once(Change::Solved(Cause::NoAddress))
            .chain(all.iter().map(solved))
            .collect(),
        Publication::Taken(taken) => {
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
    root_at: Option<SocketAddr>,
    names: Option<NamesThread>,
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
            root_at: None,
            names: None,
        }
    }

    /// Where the root certificate is served now, if it is.
    pub const fn root_at(&self) -> Option<SocketAddr> {
        self.root_at
    }

    /// The root of the installation, once its address was prepared. An answer that does not come leaves things
    /// as they were.
    fn authority(&self) -> Result<Option<Certificate>, ()> {
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| ())?;
        let found = issuing_call::ask(self.doors.issuing.as_ref(), task, &Ask::Describe {}).map_err(|_| ())?;
        let own = found.filter(|found| found.installation == self.address.installation.as_str());
        own.map(|own| Certificate::from_pem(&own.root).map_err(|_| ()))
            .transpose()
    }

    /// Publish the names and serve `root` while other devices use the installation.
    fn follow(&mut self, root: Option<&Certificate>) {
        let Some(root) = root.filter(|_| self.address.is_for_others) else {
            self.names = None;
            self.root.set(&[]);
            return;
        };
        self.root.set(root.der());
        if self.root_at.is_none() {
            // A port that another program has is tried again at the next look, and its notice says it.
            self.root_at = root_file::serve(self.doors.root, self.root.clone()).ok();
        }
        if self.names.is_none() {
            let publisher = (self.doors.publisher)(&self.address.installation);
            let interfaces = Arc::clone(&self.doors.interfaces);
            self.names = NamesThread::start(Follower::new(interfaces, publisher, Arc::clone(&self.monotonic))).ok();
        }
    }

    /// The ports that another program took from the services `owners` (INS-5.6).
    fn ports(&self, owners: &[String]) -> Vec<Change> {
        let services = Service::ALL.into_iter().filter(|service| {
            let is_installed = |owner: &String| owner == service.owner();
            owners.iter().any(is_installed)
        });
        let root = self.address.is_for_others.then_some(ROOT_PORT);
        let look = |port: u16| {
            let cause = |program| Cause::PortTaken { port, program };
            // Ports that cannot be read say nothing.
            Some(match self.doors.ports.holder(port).ok()? {
                Some(holder) if !holder.is_own => Change::Found(cause(holder.name)),
                _ => Change::Solved(cause(None)),
            })
        };
        services.map(Service::port).chain(root).filter_map(look).collect()
    }

    /// Look once: the notices that change.
    pub fn look(&mut self) -> Vec<Change> {
        let Ok(root) = self.authority() else {
            return Vec::new();
        };
        self.follow(root.as_ref());
        if root.is_none() {
            // The first start did not prepare the address yet.
            return Vec::new();
        }
        let mut owners: Vec<String> = self
            .office
            .services
            .modules()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        owners.push(Owner::Ornis.as_str().to_owned());
        let mut changes = self.ports(&owners);
        let randomness = Arc::clone(&self.randomness);
        let mut task = || TaskIdentifier::draw(randomness.as_ref()).ok();
        let (updater, now) = (Arc::clone(&self.office.updater), self.clock.now());
        let installation = &self.address.installation;
        changes.extend(
            self.leaves
                .look(updater.as_ref(), &mut task, installation, &owners, now),
        );
        if let Some(names) = &self.names {
            let names = names.names();
            changes.extend(of_names(&self.address, &names.publication));
            if names.publication != Publication::Waiting {
                let address = names.public.map(|address| address.to_string());
                let cause = |address| Cause::PublicAddress { address };
                changes.push(address.map_or_else(
                    || Change::Solved(cause(String::new())),
                    |address| Change::Found(cause(address)),
                ));
            }
        }
        changes
    }

    /// Look every minute in a thread of its own, for as long as the result is kept.
    pub fn start(mut self) -> std::io::Result<Background> {
        let (changes, received) = channel();
        let (end, ended) = channel::<()>();
        let go_on = move || {
            while changes.send(self.look()).is_ok() {
                use std::sync::mpsc::RecvTimeoutError::Timeout;
                if ended.recv_timeout(ASK_AGAIN) != Err(Timeout) {
                    return;
                }
            }
        };
        std::thread::Builder::new().name("network".to_owned()).spawn(go_on)?;
        Ok(Background {
            changes: received,
            _end: end,
        })
    }
}

/// The watch in its thread. When it is dropped the thread ends, without a wait for an updater that is busy.
pub struct Background {
    changes: Receiver<Vec<Change>>,
    _end: std::sync::mpsc::Sender<()>,
}

impl Background {
    /// Change `board` with what was found since the last time.
    pub fn apply(&self, board: &mut Board, now: SystemTime) {
        for change in self.changes.try_iter().flatten() {
            change.apply(board, now);
        }
    }
}

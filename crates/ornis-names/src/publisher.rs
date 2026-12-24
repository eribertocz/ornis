//! The names follow the computer (NET-2.8): they are published on the adapter that reaches the other devices,
//! and again when its address changes or the computer wakes up, without a person. A name that another device answers
//! leaves the network alone, and is tried again at each look (NET-2.2).

use crate::{InstallationName, OwnAddress, RegisterFailure, Registration, Responder, ResponderError, ServiceName};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// How long an address that this computer lost may still be answered for it: what the devices remember of a name
/// lasts as long (RFC 6762, 10).
const REMEMBERED: Duration = Duration::from_secs(120);

/// A responder that several names use at the same time.
pub type SharedResponder = Box<dyn Responder + Send + Sync>;

/// What starts a responder on one adapter.
pub trait StartResponder: Send {
    /// A responder that answers only through the adapter of `own`.
    fn start(&self, own: OwnAddress) -> Result<SharedResponder, ResponderError>;
}

/// What asks the network who answers names now, without what any responder remembers.
pub trait NetworkQuestion: Send {
    /// The addresses that each of `names` has on the adapter of `own`, in the same order. A question that could not
    /// be asked is a failure, and never the same as one that nobody answered.
    fn ask(&self, own: OwnAddress, names: &[ServiceName]) -> Result<Vec<Vec<IpAddr>>, ResponderError>;
}

/// A name of the installation that another device answers (NET-2.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenName {
    /// The name.
    pub name: ServiceName,
    /// The address of that device, when it is known.
    pub address: Option<IpAddr>,
}

/// How the names are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Publication {
    /// Nothing was tried yet.
    #[default]
    Waiting,
    /// The computer has no address that reaches the other devices.
    NoAddress,
    /// What is on the network.
    On {
        /// The address that every published name gives.
        address: Ipv4Addr,
        /// How many names are published.
        published: usize,
        /// The names that other devices answer, which are not published.
        taken: Vec<TakenName>,
    },
}

/// The responder of the names, on one adapter.
struct Published {
    own: OwnAddress,
    responder: SharedResponder,
}

/// One name and how it is.
struct Name {
    name: ServiceName,
    held: Option<Box<dyn Registration>>,
    taken: Option<TakenName>,
}

/// What keeps the names of one installation on the network.
pub struct Publisher {
    names: Vec<Name>,
    start: Box<dyn StartResponder>,
    question: Box<dyn NetworkQuestion>,
    published: Option<Published>,
    publication: Publication,
    /// The addresses of this computer, each with the moment when it lost it.
    had: Vec<(IpAddr, Option<Duration>)>,
}

impl Publisher {
    /// The names of `installation`, published by the responders that `start` gives and looked for with
    /// `question`.
    pub fn new(
        installation: &InstallationName,
        start: Box<dyn StartResponder>,
        question: Box<dyn NetworkQuestion>,
    ) -> Self {
        let name = |name| Name {
            name,
            held: None,
            taken: None,
        };
        Self {
            names: ServiceName::all(installation).map(name).into(),
            start,
            question,
            published: None,
            publication: Publication::Waiting,
            had: Vec::new(),
        }
    }

    /// How the names are.
    pub const fn publication(&self) -> &Publication {
        &self.publication
    }

    /// Follow the computer, whose address is `own` at the moment `now` of a clock that only goes on. Every name is
    /// published again when the address changed, and with `again`, after the computer woke up; one that is not
    /// published is tried at each call.
    pub fn follow(&mut self, own: Option<OwnAddress>, again: bool, now: Duration) {
        self.remember(own, now);
        let is_same = self.published.as_ref().map(|published| published.own) == own;
        if !is_same || again {
            self.end();
        }
        let Some(own) = own else {
            self.publication = Publication::NoAddress;
            return;
        };
        if self.published.is_none() {
            // One that does not start is tried at the next call.
            let responder = self.start.start(own).ok();
            self.published = responder.map(|responder| Published { own, responder });
        }
        self.publish(own);
    }

    /// Ask for every name as another device would. One that another device answers leaves the network, and when one
    /// has no answer all are published again. What could not be asked changes nothing.
    pub fn check(&mut self, now: Duration) {
        let Some(own) = self.published.as_ref().map(|published| published.own) else {
            return;
        };
        let held: Vec<ServiceName> = self
            .names
            .iter()
            .filter(|name| name.held.is_some())
            .map(Name::named)
            .collect();
        let Ok(heard) = self.question.ask(own, &held) else {
            return;
        };
        let mut is_silent = false;
        for (asked, heard) in held.iter().zip(heard) {
            is_silent |= heard.is_empty();
            if let Some(other) = self.other_device(&heard)
                && let Some(name) = self.names.iter_mut().find(|name| name.name == *asked)
            {
                name.is_taken(Some(other));
            }
        }
        if is_silent {
            self.follow(Some(own), true, now);
        } else {
            self.tell(own);
        }
    }

    /// Remove every name from the network.
    pub fn end(&mut self) {
        for name in &mut self.names {
            name.held = None;
        }
        if let Some(published) = self.published.take() {
            published.responder.close();
        }
    }

    /// Know the address `own`, and forget those that were lost long ago.
    fn remember(&mut self, own: Option<OwnAddress>, now: Duration) {
        let own = own.map(|own| IpAddr::from(own.address));
        for (address, lost) in &mut self.had {
            if Some(*address) == own {
                *lost = None;
            } else {
                lost.get_or_insert(now);
            }
        }
        let is_fresh = |lost: Option<Duration>| lost.is_none_or(|lost| now.saturating_sub(lost) < REMEMBERED);
        self.had.retain(|(_, lost)| is_fresh(*lost));
        if let Some(own) = own
            && !self.had.iter().any(|(address, _)| *address == own)
        {
            self.had.push((own, None));
        }
    }

    /// The first address of `heard` that is of another device.
    fn other_device(&self, heard: &[IpAddr]) -> Option<IpAddr> {
        let is_own = |address: &&IpAddr| self.had.iter().any(|(own, _)| own == *address);
        heard.iter().find(|address| !is_own(address)).copied()
    }

    /// Publish every name that is not on the network, unless another device answers it: it is never changed for
    /// another (NET-2.2).
    fn publish(&mut self, own: OwnAddress) {
        let missing: Vec<usize> = (0..self.names.len())
            .filter(|name| self.names[*name].held.is_none())
            .collect();
        let Some(published) = self.published.as_ref().filter(|_| !missing.is_empty()) else {
            return self.tell(own);
        };
        let asked: Vec<ServiceName> = missing.iter().map(|name| self.names[*name].named()).collect();
        // When it could not be asked, the responder itself still asks before it answers a name (RFC 6762, 8.1).
        let heard = self.question.ask(own, &asked);
        let heard = heard.unwrap_or_else(|_| vec![Vec::new(); asked.len()]);
        let others: Vec<Option<IpAddr>> = heard.iter().map(|heard| self.other_device(heard)).collect();
        let (responder, address) = (published.responder.as_ref(), [IpAddr::from(own.address)]);
        // At the same time: one after the other they would take longer than NET-2.8 gives.
        let results: Vec<_> = std::thread::scope(|scope| {
            let publish = |(name, other): (&ServiceName, &Option<IpAddr>)| {
                let (name, is_free) = (name.clone(), other.is_none());
                scope.spawn(move || is_free.then(|| responder.register(&name, &address)))
            };
            let publishing: Vec<_> = asked.iter().zip(&others).map(publish).collect();
            publishing.into_iter().map(|one| one.join().unwrap_or(None)).collect()
        });
        for ((name, other), result) in missing.into_iter().zip(others).zip(results) {
            let name = &mut self.names[name];
            match (result, other) {
                (Some(Ok(held)), _) => (name.held, name.taken) = (Some(held), None),
                // The responder failed: it says nothing of any device, and is tried again.
                (Some(Err(RegisterFailure::Responder(_))), _) => {}
                (Some(Err(RegisterFailure::Conflict)), other) | (None, other) => name.is_taken(other),
            }
        }
        self.tell(own);
    }

    /// Say how the names are.
    fn tell(&mut self, own: OwnAddress) {
        self.publication = Publication::On {
            address: own.address,
            published: self.names.iter().filter(|name| name.held.is_some()).count(),
            taken: self.names.iter().filter_map(|name| name.taken.clone()).collect(),
        };
    }
}

impl Name {
    fn named(&self) -> ServiceName {
        self.name.clone()
    }

    /// Another device, at `address` when it is known, answers it. An address that was known stays.
    fn is_taken(&mut self, address: Option<IpAddr>) {
        self.held = None;
        let before = self.taken.as_ref().and_then(|taken| taken.address);
        self.taken = Some(TakenName {
            name: self.name.clone(),
            address: address.or(before),
        });
    }
}

impl Drop for Publisher {
    fn drop(&mut self) {
        self.end();
    }
}

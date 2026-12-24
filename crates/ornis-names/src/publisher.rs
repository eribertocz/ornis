//! The names follow the computer (NET-2.8): they are published on the adapter that reaches the other devices,
//! and again when its address changes or the computer wakes up, without a person.

use crate::{
    InstallationName, NameQuestion, OwnAddress, Proof, RegisterFailure, Registration, Responder, ResponderError,
    ServiceName,
};
use std::net::{IpAddr, Ipv4Addr};

/// A responder that several names use at the same time.
pub type SharedResponder = Box<dyn Responder + Send + Sync>;

/// What starts a responder on one adapter.
pub trait StartResponder: Send {
    /// A responder that answers only through the adapter of `own`.
    fn start(&self, own: OwnAddress) -> Result<SharedResponder, ResponderError>;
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
    /// Every name gives this address.
    Published(Ipv4Addr),
    /// The computer has no address that reaches the other devices.
    NoAddress,
    /// Other devices answer these names, and none of the installation is published.
    Taken(Vec<TakenName>),
    /// The responder failed: it is tried again.
    Failed,
}

/// The names while they are published.
struct Published {
    own: OwnAddress,
    held: Vec<Box<dyn Registration>>,
    responder: SharedResponder,
}

impl Published {
    /// Remove the names from the network, and then their responder.
    fn end(self) {
        drop(self.held);
        self.responder.close();
    }
}

/// What keeps the names of one installation on the network.
pub struct Publisher {
    names: [ServiceName; 5],
    start: Box<dyn StartResponder>,
    question: Box<dyn NameQuestion + Send + Sync>,
    published: Option<Published>,
    publication: Publication,
    /// The addresses that this computer had: another program may still remember them, and they are not
    /// those of another device.
    had: Vec<IpAddr>,
}

impl Publisher {
    /// The names of `installation`, published by the responders that `start` gives and proved with
    /// `question`.
    pub fn new(
        installation: &InstallationName,
        start: Box<dyn StartResponder>,
        question: Box<dyn NameQuestion + Send + Sync>,
    ) -> Self {
        Self {
            names: ServiceName::all(installation),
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

    /// Follow the computer, whose address is `own` now. The names are published again when it changed, when
    /// they are not published, and with `again`, after the computer woke up.
    pub fn follow(&mut self, own: Option<OwnAddress>, again: bool) {
        let is_same = own.is_some() && self.published.as_ref().map(|published| published.own) == own;
        if is_same && !again {
            return;
        }
        self.end();
        let Some(own) = own else {
            self.publication = Publication::NoAddress;
            return;
        };
        self.publication = self.publish(own);
    }

    /// Ask for every name as another device would (NET-2.2). When another device answers one, or none of
    /// this computer does, the names are published again, which finds out why.
    pub fn check(&mut self) {
        let Some(own) = self.published.as_ref().map(|published| published.own) else {
            return;
        };
        let question = self.question.as_ref();
        let proofs = std::thread::scope(|scope| {
            let ask = |name: &ServiceName| {
                let host = name.host();
                scope.spawn(move || question.prove(&host, own.address.into()))
            };
            let asked = self.names.each_ref().map(ask);
            asked.map(|asked| asked.join().unwrap_or(Proof::Silent))
        });
        let names = self.names.iter().zip(proofs);
        let taken: Vec<TakenName> = names
            .filter_map(|(name, proof)| match proof {
                Proof::Taken(address) if !self.had.contains(&address) => Some(TakenName {
                    name: name.clone(),
                    address: Some(address),
                }),
                _ => None,
            })
            .collect();
        if !taken.is_empty() {
            self.end();
            self.publication = Publication::Taken(taken);
        } else if proofs.contains(&Proof::Silent) {
            self.follow(Some(own), true);
        }
    }

    /// Remove every name from the network.
    pub fn end(&mut self) {
        if let Some(published) = self.published.take() {
            published.end();
        }
    }

    /// Publish every name for `own`, all of them or none: a name that another device answers is never
    /// changed for another (NET-2.2).
    fn publish(&mut self, own: OwnAddress) -> Publication {
        let address = IpAddr::from(own.address);
        if !self.had.contains(&address) {
            self.had.push(address);
        }
        let Ok(responder) = self.start.start(own) else {
            return Publication::Failed;
        };
        let had = &self.had;
        // At the same time: one after the other they would take longer than NET-2.8 gives.
        let results = std::thread::scope(|scope| {
            let responder = &responder;
            let question = self.question.as_ref();
            let publish = |name| scope.spawn(move || publish_one(responder.as_ref(), question, name, address, had));
            let publishing = self.names.each_ref().map(publish);
            publishing.map(|one| one.join().unwrap_or(Err(Failure::Responder)))
        });
        let (mut held, mut taken, mut has_failed) = (Vec::new(), Vec::new(), false);
        for (name, result) in self.names.iter().zip(results) {
            match result {
                Ok(registration) => held.push(registration),
                Err(Failure::Responder) => has_failed = true,
                Err(Failure::Taken(address)) => taken.push(TakenName {
                    name: name.clone(),
                    address,
                }),
            }
        }
        let published = Published { own, held, responder };
        if taken.is_empty() && !has_failed {
            self.published = Some(published);
            return Publication::Published(own.address);
        }
        published.end();
        if taken.is_empty() {
            Publication::Failed
        } else {
            Publication::Taken(taken)
        }
    }
}

impl Drop for Publisher {
    fn drop(&mut self) {
        self.end();
    }
}

/// Why one name was not published.
enum Failure {
    /// Another device, at this address, answers it.
    Taken(Option<IpAddr>),
    /// The responder failed.
    Responder,
}

/// Publish `name` for `address`, unless a device at none of the addresses `had` answers it.
fn publish_one(
    responder: &(dyn Responder + Send + Sync),
    question: &(dyn NameQuestion + Send + Sync),
    name: &ServiceName,
    address: IpAddr,
    had: &[IpAddr],
) -> Result<Box<dyn Registration>, Failure> {
    let other_device = || {
        responder.answering_address(name).ok().flatten()?;
        // The responder of the system may remember a device that is gone: only one that answers now counts.
        match question.prove(&name.host(), address) {
            Proof::Taken(other) if !had.contains(&other) => Some(other),
            _ => None,
        }
    };
    if let Some(other) = other_device() {
        return Err(Failure::Taken(Some(other)));
    }
    match responder.register(name, &[address]) {
        Ok(registration) => Ok(registration),
        Err(RegisterFailure::Conflict) => Err(Failure::Taken(other_device())),
        Err(RegisterFailure::Responder(_)) => Err(Failure::Responder),
    }
}

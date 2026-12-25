//! What `ornis` does for an address with a domain while it runs: the rules of the firewall, the certificate of each
//! service and its notices.

use crate::domain::public::PublicCertificates;
use crate::domain::told::ToldOfCompany;
use crate::network::address::{self, Address, AddressError};
use crate::network::{Change, Look, Renewed, owners_of, ports_taken};
use crate::office::Office;
use crate::updater_call::{Answer, Operation, Secret, UpdaterError, ask, ask_for};
use ornis_authority::{SEVERE_REMAINING, Validity};
use ornis_clock::Clock;
use ornis_local_call::CallError;
use ornis_module::Owner;
use ornis_notices::{Cause, CertificateLevel};
use ornis_ports::Ports;
use ornis_random::{Randomness, TaskIdentifier};
use ornis_schedule::ASK_AGAIN;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How often the certificate of a company is compared with that of each service, when nothing changed it.
const COMPARE: Duration = Duration::from_secs(60 * 60);

/// How near the end of a certificate that this installation did not sign is at `now` (NET-3.4): `None` before its last third.
pub fn certificate_level(validity: Validity, now: SystemTime) -> Option<CertificateLevel> {
    let left = validity.not_after.duration_since(now).unwrap_or_default();
    if left <= SEVERE_REMAINING {
        return Some(CertificateLevel::Ending);
    }
    (left <= validity.life() / 3).then_some(CertificateLevel::LastThird)
}

/// The watch between two looks.
pub struct DomainWatch {
    address: Address,
    domain: ornis_certificates::Address,
    office: Office,
    ports: Arc<dyn Ports>,
    clock: Arc<dyn Clock + Send + Sync>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    /// Operation 4 as it ended (NET-5.9).
    prepared: Option<Operation>,
    is_undone: bool,
    /// Which services were told of the certificate of the company.
    told: Option<ToldOfCompany>,
    /// The certificates of the public authority; none when the company brings its own.
    public: Option<PublicCertificates>,
    /// The certificate of the company that the console has.
    company: Option<Validity>,
    /// When it is compared again.
    compare: Option<SystemTime>,
}

impl DomainWatch {
    /// The watch of `address`, whose services are under `domain`.
    pub fn new(
        (address, domain): (Address, ornis_certificates::Address),
        office: Office,
        ports: Arc<dyn Ports>,
        clock: Arc<dyn Clock + Send + Sync>,
        randomness: Arc<dyn Randomness + Send + Sync>,
    ) -> Self {
        Self {
            address,
            domain,
            office,
            ports,
            clock,
            randomness,
            prepared: None,
            is_undone: false,
            public: None,
            told: None,
            company: None,
            compare: None,
        }
    }

    /// The same, with the certificates of a public authority (NET-3.1).
    pub fn with_public(self, public: PublicCertificates) -> Self {
        Self {
            public: Some(public),
            ..self
        }
    }

    /// The same, with what the last start told the services of the certificate of a company.
    pub fn with_told(self, told: ToldOfCompany) -> Self {
        Self {
            told: Some(told),
            ..self
        }
    }

    fn task(&self) -> Option<TaskIdentifier> {
        TaskIdentifier::draw(self.randomness.as_ref()).ok()
    }

    /// Have the rules of the firewall in force. There is no root to trust, and port 80 stays closed (NET-3.3, NET-4.5).
    fn prepare(&mut self) {
        let wanted = self.address.preparation(None);
        if self.prepared.as_ref() != Some(&wanted) {
            self.prepared = None;
            let asked = self.task().map(|task| ask(self.office.updater.as_ref(), task, &wanted));
            if matches!(asked, Some(Ok(()))) {
                self.prepared = Some(wanted);
            }
        }
    }

    /// Ask the updater about the certificate of `owner`, and what its answer says of the call itself (ARC-1.4).
    fn ask(&self, owner: &str, secret: Secret, changes: &mut Vec<Change>) -> Option<Answer> {
        let module = owner.to_owned();
        let operation = Operation::WriteSecret { module, secret };
        let answer = ask_for(self.office.updater.as_ref(), self.task()?, &operation);
        match &answer {
            Err(UpdaterError::Call(CallError::Taken)) => changes.push(Change::Found(Cause::LocalCallTaken)),
            Ok(_) | Err(UpdaterError::Refused(_)) => changes.push(Change::Solved(Cause::LocalCallTaken)),
            Err(UpdaterError::Call(_) | UpdaterError::Answer) => {}
        }
        answer.ok()
    }

    /// Give every service of `owners` the certificate of the company that the console has (NET-3.6).
    fn share(&mut self, owners: &[String], now: SystemTime, changes: &mut Vec<Change>) {
        if self
            .compare
            .is_some_and(|compare| now < compare && compare <= now + COMPARE)
        {
            return;
        }
        let address = || self.domain.to_string();
        let console = Owner::Ornis.as_str();
        let Some(there) = self.ask(console, Secret::InPlace { address: address() }, changes) else {
            return;
        };
        let mut is_done = true;
        for owner in owners.iter().filter(|owner| *owner != console && there.chain.is_some()) {
            let Some(name) = self.domain.name_of(owner) else {
                continue;
            };
            let before = self.ask(owner, Secret::InPlace { address: address() }, changes);
            let end = before.as_ref().and_then(|before| before.certificate);
            let end = end.map(|period| Validity::from(period).not_after);
            let renewed = |before| {
                let owner = owner.clone();
                Change::Renewed(Renewed { owner, before })
            };
            if before.is_some_and(|before| before.chain == there.chain) {
                let to_tell = self.told.as_mut().and_then(|told| told.to_tell(&name));
                changes.extend(to_tell.map(renewed));
                continue;
            }
            if let Some(told) = &mut self.told {
                told.begin(&name, end);
            }
            let given = self.ask(owner, Secret::SameCertificate { address: address() }, changes);
            is_done &= given.is_some();
            changes.extend(given.map(|_| renewed(end)));
        }
        self.company = there.certificate.map(Validity::from);
        // One that a service did not take is tried again at the next look.
        self.compare = is_done.then_some(now + COMPARE);
    }
}

impl Look for DomainWatch {
    fn look(&mut self) -> Vec<Change> {
        if self.is_undone {
            return Vec::new();
        }
        self.prepare();
        let owners = owners_of(&self.office);
        let mut changes = ports_taken(self.ports.as_ref(), &owners, None);
        let now = self.clock.now();
        if let Some(mut public) = self.public.take() {
            let mut calls = Vec::new();
            let address = || self.domain.to_string();
            let mut ask = |owner: &str| self.ask(owner, Secret::InPlace { address: address() }, &mut calls);
            let looked = public.look(&owners, &mut ask);
            self.public = Some(public);
            changes.extend(calls.into_iter().chain(looked));
            return changes;
        }
        self.share(&owners, now, &mut changes);
        if let Some(validity) = self.company {
            let cause = |level| Cause::CompanyCertificate {
                level,
                end: validity.not_after,
            };
            changes.push(certificate_level(validity, now).map_or_else(
                || Change::Solved(cause(CertificateLevel::LastThird)),
                |level| Change::Found(cause(level)),
            ));
        }
        changes
    }

    fn undo(&mut self, task: TaskIdentifier) -> Result<(), AddressError> {
        self.is_undone = true;
        if let Some(public) = &mut self.public {
            public.give_up();
        }
        address::undo(self.office.updater.as_ref(), task, &self.address)
    }
    fn rest(&self) -> Duration {
        self.public.as_ref().map_or(ASK_AGAIN, PublicCertificates::rest)
    }
}

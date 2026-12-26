//! One order, from the authority to the service (NET-3.7, NET-3.9): each look does what can be done now, and says whether
//! somebody else has to do something first. What it keeps is written before the next step, so a cut at any point leaves
//! an order that goes on.

use crate::domain::orders::Entry;
use crate::domain::trouble::Trouble;
use crate::network::issuing_call::{self, Ask, IssuingError, Told};
use crate::updater_call::{self, Operation, Outcome, Secret, UpdaterError};
use ornis_acme::{Account, AcmeAuthority, AcmeError, OrderStep};
use ornis_certificates::{Invalid, TrustedRoots, bring_root};
use ornis_clock::{Clock, Lifetime, Monotonic};
use ornis_local_call::Caller;
use ornis_random::{Randomness, TaskIdentifier};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How long the DNS server may take to answer the record (NET-3.7, 2).
const LONGEST_RECORD: Duration = Duration::from_secs(2 * 60);
/// How long the authority may take in one attempt; after it the order waits as after a failure.
const LONGEST_ATTEMPT: Duration = Duration::from_secs(10 * 60);

/// Those who take part in an order.
#[derive(Clone)]
pub struct Parties {
    /// The public authority.
    pub authority: Arc<dyn AcmeAuthority>,
    /// The issuing helper, which writes in the domain.
    pub issuing: Arc<dyn Caller>,
    /// The updater, which has the keys of the services.
    pub updater: Arc<dyn Caller>,
    /// The roots that this computer trusts, or can bring.
    pub roots: Arc<dyn TrustedRoots>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The clock of the waits.
    pub monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// The source of the identifiers of the calls.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
}

/// The service that an order is for.
pub struct Service<'watch> {
    /// The name of its folders.
    pub owner: &'watch str,
    /// Its name in the domain.
    pub name: &'watch str,
    /// The address of the installation.
    pub address: &'watch str,
    /// The certificate that it has, which the new one replaces.
    pub current: Option<&'watch str>,
    /// When that one ends.
    pub ends: Option<SystemTime>,
}

/// What an order did in a look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Went {
    /// It waits for the DNS server or for the authority.
    Waits,
    /// The certificate is in its place.
    Ended,
}

/// The record of an attempt.
struct Record {
    /// When it is waited for no longer.
    ends: Lifetime,
    is_added: bool,
}

/// What this program did for an order since it took it up. It is only in the memory: after a cut it is done again.
pub struct Attempt {
    ends: Lifetime,
    record: Option<Record>,
    is_answered: bool,
    /// Whether the authority accepted a new order, until it is told.
    pub is_accepted: bool,
    /// Whether the order that was kept was gone, and a new one was asked.
    was_gone: bool,
}

impl Attempt {
    /// An attempt that begins now on `monotonic`.
    pub fn begin(monotonic: &dyn Monotonic) -> Self {
        Self {
            ends: Lifetime::starting_now(monotonic, LONGEST_ATTEMPT),
            record: None,
            is_answered: false,
            is_accepted: false,
            was_gone: false,
        }
    }
}

/// An order that goes on.
pub struct Going<'watch> {
    /// The service.
    pub service: Service<'watch>,
    /// What is kept of it.
    pub entry: &'watch mut Entry,
    /// What was done in this attempt.
    pub attempt: &'watch mut Attempt,
    /// Writes the entry on the disk.
    pub keep: &'watch mut dyn FnMut(&Entry) -> Result<(), Trouble>,
}

impl Going<'_> {
    fn keep(&mut self) -> Result<(), Trouble> {
        (self.keep)(self.entry)
    }
}

impl Parties {
    fn task(&self) -> Result<TaskIdentifier, Trouble> {
        TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| Trouble::Here)
    }

    /// Ask the issuing helper for `operation`.
    pub fn helper(&self, operation: &Ask) -> Result<Told, Trouble> {
        issuing_call::ask_for(self.issuing.as_ref(), self.task()?, operation).map_err(|error| match error {
            IssuingError::Refused(reason) if reason == "dns-unreachable" => Trouble::DnsAbsent,
            IssuingError::Refused(_) => Trouble::DnsRefused,
            IssuingError::Call(_) | IssuingError::Answer => Trouble::Here,
        })
    }

    /// Ask the updater for `secret` of a service: its answer, or the word of its refusal, if it is one.
    fn updater(&self, owner: &str, secret: Secret) -> Result<updater_call::Answer, Option<String>> {
        let module = owner.to_owned();
        let operation = Operation::WriteSecret { module, secret };
        let task = self.task().map_err(|_| None)?;
        updater_call::ask_for(self.updater.as_ref(), task, &operation).map_err(|error| match error {
            UpdaterError::Refused(answer) if answer.outcome == Outcome::Refused => answer.reason,
            _ => None,
        })
    }

    /// Delete the value of the challenge, because its order ended or does not go on now. The helper deletes it by itself
    /// when the DNS server does not answer today.
    pub fn clean(&self, going: &mut Going<'_>) -> Result<(), Trouble> {
        let Some(value) = going.entry.value.clone() else {
            return Ok(());
        };
        let name = going.service.name.to_owned();
        if self.helper(&Ask::RemoveChallenge { name, value }) == Err(Trouble::Here) {
            return Err(Trouble::Here);
        }
        going.entry.value = None;
        going.keep()
    }

    /// Add `value` to the domain, once for each attempt, because the helper forgets the orders when it starts: whether the
    /// DNS server took it.
    fn add_record(&self, value: &str, going: &mut Going<'_>) -> Result<bool, Trouble> {
        let record = going.attempt.record.get_or_insert_with(|| Record {
            ends: Lifetime::starting_now(self.monotonic.as_ref(), LONGEST_RECORD),
            is_added: false,
        });
        if record.is_added {
            return Ok(true);
        }
        if going.entry.value.as_deref() != Some(value) {
            self.clean(going)?;
            going.entry.value = Some(value.to_owned());
        }
        // Also when it is the same: the last time may have failed.
        going.keep()?;
        let (name, value) = (going.service.name.to_owned(), value.to_owned());
        let is_added = match self.helper(&Ask::AddChallenge { name, value }) {
            Err(Trouble::DnsAbsent) => false,
            added => added.map(|_| true)?,
        };
        if let Some(record) = &mut going.attempt.record {
            record.is_added = is_added;
        }
        Ok(is_added)
    }

    /// Prove the name with `value`: the authority is told only when the DNS server itself answers the record (NET-3.7).
    /// Whether it was told.
    fn prove(&self, account: &Account, order: &str, value: &str, going: &mut Going<'_>) -> Result<bool, Trouble> {
        let mut is_there = self.add_record(value, going)?;
        if is_there {
            let (name, value) = (going.service.name.to_owned(), value.to_owned());
            is_there = match self.helper(&Ask::HasChallenge { name, value }) {
                Err(Trouble::DnsAbsent) => false,
                answered => answered?.is_there,
            };
        }
        if is_there {
            self.authority.answer(account, order)?;
            going.attempt.is_answered = true;
            return Ok(true);
        }
        let is_late = |record: &Record| record.ends.remaining(self.monotonic.as_ref()).is_none();
        if going.attempt.record.as_ref().is_some_and(is_late) {
            return Err(Trouble::DnsAbsent);
        }
        Ok(false)
    }

    /// The order of the entry, or a new one, which is kept before anything is done with it (NET-3.9, 3).
    fn order(&self, account: &Account, going: &mut Going<'_>) -> Result<String, Trouble> {
        let service = &going.service;
        let order = match &going.entry.order {
            Some(order) => order.clone(),
            None => {
                let order = self.authority.order(account, service.name, service.current)?;
                going.attempt.is_accepted = true;
                // Now, because after a cut the new one may already be in its place.
                going.entry.replaces(service.ends);
                order
            }
        };
        going.entry.order = Some(order.clone());
        going.keep()?;
        Ok(order)
    }

    /// Give the authority the request that the updater made.
    fn finalize(&self, account: &Account, order: &str, service: &Service<'_>) -> Result<(), Trouble> {
        let address = service.address.to_owned();
        let made = self.updater(service.owner, Secret::Request { address });
        let request = made.ok().and_then(|made| made.request).ok_or(Trouble::Here)?;
        Ok(self.authority.finalize(account, order, &request)?)
    }

    /// Give the updater the certificate, which it checks before the one in use leaves its place (NET-3.9, 2).
    fn install(&self, account: &Account, order: &str, service: &Service<'_>) -> Result<(), Trouble> {
        let address = service.address.to_owned();
        let certificate = self.authority.certificate(account, order)?;
        // The updater decides only with the roots that are in the store already, and asks nobody for another.
        bring_root(&certificate, self.roots.as_ref(), self.clock.now());
        let issued = Secret::Issued {
            address,
            certificate: certificate.clone(),
        };
        let word = match self.updater(service.owner, issued) {
            Ok(_) => return Ok(()),
            Err(word) => word.ok_or(Trouble::Here)?,
        };
        Err(Invalid::of_word(&word, &certificate, service.name).map_or(Trouble::Here, Trouble::Invalid))
    }

    /// Do the next step of the order: `None` when there is another one to do now.
    fn step(&self, account: &Account, going: &mut Going<'_>) -> Result<Option<Went>, Trouble> {
        let order = self.order(account, going)?;
        let step = self.authority.look(account, &order);
        // One that ended before this attempt did anything with it did so while the computer was off.
        let is_old = !going.attempt.is_answered && step == Ok(OrderStep::Failed);
        if (is_old || step == Err(AcmeError::Gone)) && !going.attempt.was_gone {
            going.attempt.was_gone = true;
            going.entry.order = None;
            return Ok(None);
        }
        Ok(match step? {
            OrderStep::Challenge { value } if !going.attempt.is_answered => {
                let is_told = self.prove(account, &order, &value, going)?;
                (!is_told).then_some(Went::Waits)
            }
            OrderStep::Checking | OrderStep::Challenge { .. } => {
                if let Some(value) = going.entry.value.clone() {
                    self.add_record(&value, going)?;
                }
                Some(Went::Waits)
            }
            OrderStep::Ready => {
                self.finalize(account, &order, &going.service)?;
                None
            }
            OrderStep::Issuing => Some(Went::Waits),
            OrderStep::Issued => {
                self.install(account, &order, &going.service)?;
                Some(Went::Ended)
            }
            OrderStep::Failed => return Err(AcmeError::Refused.into()),
        })
    }

    /// Go on with an order until it waits, ends or fails.
    pub fn advance(&self, account: &Account, going: &mut Going<'_>) -> Result<Went, Trouble> {
        /// More steps than an order has, so that an authority that always says the same holds nobody.
        const MOST_STEPS: usize = 8;
        for _ in 0..MOST_STEPS {
            if going.attempt.ends.remaining(self.monotonic.as_ref()).is_none() {
                return Err(AcmeError::Unreachable.into());
            }
            if let Some(went) = self.step(account, going)? {
                return Ok(went);
            }
        }
        Ok(Went::Waits)
    }
}

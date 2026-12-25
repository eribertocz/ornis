//! The certificates of a public authority (NET-3.4, NET-3.9, NET-3.10): which name needs one now, one order at a time,
//! and what a person has to know of it.

use crate::domain::account::KeptAccount;
use crate::domain::in_use::{AskInPlace, Current, InUse};
use crate::domain::order::{Attempt, Going, Parties, Service, Went};
use crate::domain::orders::{Entry, Orders, Renewal};
use crate::domain::renewal::{renewal_of, renewal_without_answer};
use crate::domain::shown::Shown;
use crate::domain::told::Told;
use crate::domain::trouble::Trouble;
use crate::network::issuing_call::Ask;
use crate::network::{Change, Renewed};
use ornis_acme::AcmeError;
use ornis_certificates::Address;
use ornis_clock::{Clock, Lifetime};
use ornis_configuration::HttpsAddress;
use ornis_durable::Disk;
use ornis_notices::Cause;
use ornis_schedule::ASK_AGAIN;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How often the DNS server and the authority are asked again (NET-3.7, 2).
const PAUSE: Duration = Duration::from_secs(5);
/// How long a look may go on with one name after another.
const LONGEST_LOOK: Duration = Duration::from_secs(60);
/// How often the authority is asked for its terms while a person did not accept them.
const TERMS_AGAIN: Duration = Duration::from_secs(60 * 60);

/// The order that goes on.
struct Active {
    name: String,
    attempt: Attempt,
}

/// The doors and the files of the certificates of a public authority.
#[derive(Clone)]
pub struct PublicDoors {
    /// Who takes part in an order.
    pub parties: Parties,
    /// The authority of the configuration.
    pub directory: HttpsAddress,
    /// The secret folder of `ornis`, which has the account.
    pub secrets: Arc<dyn Disk>,
    /// The state folder, which has the orders.
    pub state: Arc<dyn Disk>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// What the console shows of it.
    pub shown: Shown,
}

/// The certificates between two looks.
pub struct PublicCertificates {
    doors: PublicDoors,
    address: Address,
    orders: Orders,
    /// What the disk has of them.
    kept: Orders,
    current: InUse,
    /// Why the names that wait for somebody of this installation do. What else a name has is in its entry.
    waiting: BTreeMap<String, Trouble>,
    active: Option<Active>,
    account: Option<KeptAccount>,
    /// While it lasts, the authority is not asked again for the terms that a person did not accept yet.
    refused_terms: Option<Lifetime>,
    told: Told,
    /// The names that wait for somebody of this installation until the next look.
    put_off: BTreeSet<String>,
}

impl PublicCertificates {
    /// The certificates of the services of `address`, with the `orders` that the state folder has.
    pub fn new(doors: PublicDoors, address: Address, mut orders: Orders) -> Self {
        let kept = orders.clone();
        orders.keep_only(&address.names());
        let account = KeptAccount::read(doors.secrets.as_ref(), &doors.directory);
        Self {
            account: account.ok().flatten(),
            told: Told::new(doors.parties.monotonic.clone()),
            doors,
            address,
            orders,
            kept,
            current: InUse::default(),
            waiting: BTreeMap::new(),
            active: None,
            refused_terms: None,
            put_off: BTreeSet::new(),
        }
    }

    /// Take an account that a person accepted since the last look: what waited for it is asked now.
    fn read_account(&mut self, changes: &mut Vec<Change>) {
        let read = KeptAccount::read(self.doors.secrets.as_ref(), &self.doors.directory);
        let Ok(account) = read else { return };
        if account != self.account {
            let is_there = account.is_some();
            self.account = account;
            self.refused_terms = None;
            if is_there {
                self.orders.all_mut().for_each(|(_, entry)| entry.again());
                changes.push(Change::Solved(Cause::CertificateTerms));
            }
        }
    }

    /// Decide when `name` is renewed, and ask the authority for its window when it is time (NET-3.10). Whether the
    /// authority answered.
    fn plan(&mut self, name: &str, now: SystemTime) -> bool {
        let Some(current) = self.current.of(name) else {
            return true;
        };
        let entry = self.orders.of(name);
        if !Renewal::is_to_ask(entry.renewal.as_ref(), &current.fingerprint, now) {
            return true;
        }
        if entry.limit(now).is_some() {
            return true;
        }
        let certificate = (current.fingerprint.as_str(), current.validity);
        let randomness = self.doors.parties.randomness.as_ref();
        let answered = self.doors.parties.authority.window(&current.chain);
        let before = entry.renewal.as_ref();
        let renewal = match answered {
            Ok(window) => renewal_of(certificate, window, before, now, randomness),
            Err(_) => renewal_without_answer(certificate, before, now, randomness),
        };
        self.orders.of_mut(name).renewal = Some(renewal);
        if let Err(AcmeError::Limit(until)) = answered {
            self.orders.all_mut().for_each(|(_, entry)| entry.limited(now, until));
            self.active = None;
        }
        answered.is_ok()
    }

    /// Whether `name` needs an order at `now`: it has no certificate that serves, its hour came, or its order is open.
    fn needs_one(&self, name: &str, now: SystemTime) -> bool {
        let entry = self.orders.of(name);
        let renews = |current: &Current| {
            let valid = current.validity.not_before <= now && now < current.validity.not_after;
            let has_come = |renewal: &Renewal| renewal.certificate == current.fingerprint && renewal.at <= now;
            !valid || entry.renewal.as_ref().is_some_and(has_come)
        };
        self.current.is_known(name) && (entry.order.is_some() || self.current.of(name).is_none_or(renews))
    }

    /// Whether something is asked for `name` at `now`.
    fn is_due(&self, name: &str, now: SystemTime) -> bool {
        self.needs_one(name, now) && self.orders.of(name).may_ask(now)
    }

    /// Why `name`, which needs an order at `now`, does not get its certificate: also when it is another name that the
    /// authority asked to wait, and after a new start (NET-3.4).
    fn trouble(&self, name: &str, now: SystemTime) -> Option<Trouble> {
        let kept = self.needs_one(name, now).then(|| self.orders.of(name).cause(now));
        kept.flatten().or_else(|| self.waiting.get(name).cloned())
    }

    /// What has to be true before the authority is asked for an order: a disk that takes its address, an account whose
    /// terms are still those of today, and a permission to write in the domain.
    fn prepare(&self) -> Result<ornis_acme::Account, Trouble> {
        self.orders.keep(self.doors.state.as_ref()).map_err(|_| Trouble::Here)?;
        let account = self.account.as_ref().ok_or(AcmeError::Terms)?;
        let monotonic = self.doors.parties.monotonic.as_ref();
        if self
            .refused_terms
            .is_some_and(|refused| refused.remaining(monotonic).is_some())
        {
            return Err(AcmeError::Terms.into());
        }
        let told = self.doors.parties.helper(&Ask::DescribePermission {})?;
        told.permission.ok_or(Trouble::NoPermission)?;
        let terms = self.doors.parties.authority.terms()?;
        if terms.as_deref() != account.terms() {
            return Err(AcmeError::Terms.into());
        }
        Ok(account.account())
    }

    /// Take the trouble of `name`, whose order went no further at `now`.
    fn failed(&mut self, name: &str, trouble: Trouble, now: SystemTime, changes: &mut Vec<Change>) {
        self.active = None;
        self.waiting.remove(name);
        let has_certificate = self.current.of(name).is_some();
        let entry = self.orders.of_mut(name);
        if trouble.ends_the_order() {
            entry.order = None;
        }
        match &trouble {
            waits if waits.waits_for_us() => {
                self.put_off.insert(name.to_owned());
                self.waiting.insert(name.to_owned(), trouble.clone());
            }
            // The door of the authority is the same for every name.
            Trouble::Authority(AcmeError::Limit(until)) => {
                self.orders.all_mut().for_each(|(_, entry)| entry.limited(now, *until));
            }
            _ => entry.failed(now, trouble.clone()),
        }
        if trouble == Trouble::Authority(AcmeError::Terms) && self.account.is_some() {
            let monotonic = self.doors.parties.monotonic.as_ref();
            let is_new = self
                .refused_terms
                .is_none_or(|refused| refused.remaining(monotonic).is_none());
            if is_new {
                self.refused_terms = Some(Lifetime::starting_now(monotonic, TERMS_AGAIN));
            }
        }
        if trouble == Trouble::Authority(AcmeError::Terms) && has_certificate {
            changes.push(Change::Found(Cause::CertificateTerms));
        }
    }

    /// The attempt for `name` that goes on, or a new one, which is prepared first.
    fn take_up(&mut self, name: &str) -> (Result<ornis_acme::Account, Trouble>, Attempt) {
        if let Some(active) = self.active.take().filter(|active| active.name == name) {
            let account = self.account.as_ref().map(KeptAccount::account);
            return (account.ok_or(AcmeError::Terms.into()), active.attempt);
        }
        let attempt = Attempt::begin(self.doors.parties.monotonic.as_ref());
        (self.prepare(), attempt)
    }

    /// Go on with the order of `name`, the service `owner`: whether it waits for somebody.
    fn go_on(&mut self, (owner, name): (&str, &str), now: SystemTime, changes: &mut Vec<Change>) -> bool {
        let (account, mut attempt) = self.take_up(name);
        let current = self.current.of(name).cloned();
        let mut entry = self.orders.of(name);
        let (orders, kept, state) = (&mut self.orders, &mut self.kept, &self.doors.state);
        let mut keep = |entry: &Entry| {
            *orders.of_mut(name) = entry.clone();
            orders.keep_changes(kept, state.as_ref()).map_err(|_| Trouble::Here)
        };
        let mut going = Going {
            service: Service {
                owner,
                name,
                address: self.address.as_str(),
                current: current.as_ref().map(|current| current.chain.as_str()),
            },
            entry: &mut entry,
            attempt: &mut attempt,
            keep: &mut keep,
        };
        let parties = &self.doors.parties;
        let went = account.and_then(|account| parties.advance(&account, &mut going));
        if went != Ok(Went::Waits) {
            // The value left the domain, or the helper deletes it as soon as it answers.
            let _cleaned = parties.clean(&mut going);
        }
        *self.orders.of_mut(name) = entry;
        if std::mem::take(&mut attempt.is_accepted) || went == Ok(Went::Ended) {
            // Only an order says that the authority knows the account: its directory answers whoever asks.
            changes.push(Change::Solved(Cause::CertificateTerms));
        }
        match went {
            Ok(Went::Waits) => {
                self.waiting.remove(name);
                self.active = Some(Active {
                    name: name.to_owned(),
                    attempt,
                });
                return true;
            }
            Ok(Went::Ended) => self.succeeded((owner, name), current, now, changes),
            Err(trouble) => self.failed(name, trouble, now, changes),
        }
        false
    }

    fn succeeded(
        &mut self,
        (owner, name): (&str, &str),
        before: Option<Current>,
        now: SystemTime,
        changes: &mut Vec<Change>,
    ) {
        self.waiting.remove(name);
        // The one in its place is read again.
        self.current.forget(name);
        self.orders.of_mut(name).succeeded(now);
        self.tell((owner, name), before.map(|before| before.validity.not_after), changes);
    }

    /// Tell that the service `owner` has a new certificate for `name`, after one that ended at `before`.
    fn tell(&mut self, (owner, name): (&str, &str), before: Option<SystemTime>, changes: &mut Vec<Change>) {
        self.told.tell(name);
        let owner = owner.to_owned();
        changes.push(Change::Renewed(Renewed { owner, before }));
    }

    /// Tell again what this program may have ended without doing.
    fn tell_again(&mut self, services: &[(String, String)], changes: &mut Vec<Change>) {
        for (owner, name) in services {
            let end = self.current.of(name).map(|current| current.validity.not_after);
            if end.is_some() && self.told.is_to_tell(name, self.orders.of_mut(name)) {
                // At the quiet hour, when it needs a restart: nobody knows which one it shows.
                self.tell((owner, name), end, changes);
            }
        }
    }

    /// The notice of the certificate of `name` at `now`. One that needs an order that nobody asked for yet says nothing:
    /// a notice of before the last start is not solved.
    fn notice(&self, name: &str, now: SystemTime) -> Option<Change> {
        let has_failed = self.trouble(name, now).is_some();
        let notice = self.current.notice(name, has_failed, now)?;
        let is_open = !has_failed && self.is_due(name, now) && matches!(notice, Change::Solved(_));
        (!is_open).then_some(notice)
    }

    /// Look once at the services `owners`, whose certificates `ask` tells: the notices that change, and the services that
    /// have a new certificate.
    pub fn look(&mut self, owners: &[String], ask: AskInPlace<'_>) -> Vec<Change> {
        let now = self.doors.clock.now();
        let mut changes = Vec::new();
        self.put_off.clear();
        self.read_account(&mut changes);
        if self.doors.shown.take_again() {
            self.refused_terms = None;
            self.orders.all_mut().for_each(|(_, entry)| entry.again());
        }
        let named = |owner: &String| Some((owner.clone(), self.address.name_of(owner)?));
        let services: Vec<(String, String)> = owners.iter().filter_map(named).collect();
        // A service that is gone needs no certificate any longer.
        let is_there = |active: &Active| services.iter().any(|(_, name)| *name == active.name);
        self.active = self.active.take().filter(is_there);
        self.current.refresh(self.doors.parties.monotonic.as_ref());
        for (owner, name) in &services {
            self.current.read(owner, name, ask);
        }
        self.tell_again(&services, &mut changes);
        // An authority that does not answer is asked for no other window until the next look.
        let _all = services.iter().all(|(_, name)| self.plan(name, now));
        let ends = Lifetime::starting_now(self.doors.parties.monotonic.as_ref(), LONGEST_LOOK);
        while ends.remaining(self.doors.parties.monotonic.as_ref()).is_some() {
            let Some((owner, name)) = self.next(&services, now) else {
                break;
            };
            if self.go_on((&owner, &name), now, &mut changes) {
                break;
            }
            self.current.read(&owner, &name, ask);
        }
        self.sweep(&services, now);
        changes.extend(services.iter().filter_map(|(_, name)| self.notice(name, now)));
        // On a full disk they are only in the memory until the next change; no order goes on without its line.
        let _kept = self.orders.keep_changes(&mut self.kept, self.doors.state.as_ref());
        let trouble = |(_, name): &(String, String)| Some((name.clone(), self.trouble(name, now)?));
        self.doors.shown.set(services.iter().filter_map(trouble).collect());
        changes
    }

    /// Delete the values that no order needs now, which a helper that did not answer left there.
    fn sweep(&mut self, services: &[(String, String)], now: SystemTime) {
        let Self {
            doors, orders, active, ..
        } = self;
        let is_active = |name: &str| active.as_ref().is_some_and(|active| active.name == name);
        for (name, entry) in orders.all_mut() {
            let is_installed = services.iter().any(|(_, installed)| installed == name);
            let goes_on = is_active(name) || is_installed && entry.order.is_some() && entry.may_ask(now);
            let Some(value) = entry.value.clone().filter(|_| !goes_on) else {
                continue;
            };
            let name = name.to_owned();
            if doors.parties.helper(&Ask::RemoveChallenge { name, value }) != Err(Trouble::Here) {
                entry.value = None;
            }
        }
    }

    /// The service whose order goes on, or the next one that needs one.
    fn next(&self, services: &[(String, String)], now: SystemTime) -> Option<(String, String)> {
        let is_active = |name: &str| self.active.as_ref().is_some_and(|active| active.name == name);
        let is_next = |name: &str| !self.put_off.contains(name) && self.is_due(name, now);
        let active = services.iter().find(|(_, name)| is_active(name));
        active
            .or_else(|| services.iter().find(|(_, name)| is_next(name)))
            .cloned()
    }

    /// How long until the next look.
    pub const fn rest(&self) -> Duration {
        if self.active.is_some() { PAUSE } else { ASK_AGAIN }
    }

    /// Give up the order that goes on, because the installation leaves its address.
    pub fn give_up(&mut self) {
        let Some(active) = self.active.take() else { return };
        if let Some(value) = self.orders.of_mut(&active.name).value.take() {
            let name = active.name;
            // The helper deletes it by itself otherwise, while it is there.
            let _removed = self.doors.parties.helper(&Ask::RemoveChallenge { name, value });
        }
    }
}

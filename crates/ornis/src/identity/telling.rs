//! Telling the provider what changed of one person (ACS-4.1), always from the beginning and in one order, so
//! that a cut or a failure at any call leaves the person with no right more than before nor than after.

use crate::identity::codes::{Codes, OpenCode};
use ornis_access::{Assignment, Clients, ObservedPerson, Person, Subject, agrees, may_enter};
use ornis_clock::Clock;
use ornis_durable::DiskError;
use ornis_identity::{Account, IdentityProvider, NewAccount, ProviderError, Voided};
use std::collections::BTreeMap;
use std::fmt;

/// Why the provider was not told everything. What it still has to be told stays in the record of the
/// people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotTold {
    /// The provider did not do a call.
    Provider(ProviderError),
    /// The secret folder of `ornis` failed.
    Disk(DiskError),
    /// It did every call, and what it says of the person is not that (ACS-1.10).
    Differs,
}

impl NotTold {
    /// Whether it is about the person, and not about a provider or a disk that does not answer now.
    pub const fn is_of_the_person(self) -> bool {
        match self {
            Self::Provider(error) => !matches!(error, ProviderError::Unreachable),
            Self::Disk(_) => false,
            Self::Differs => true,
        }
    }
}

impl fmt::Display for NotTold {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Provider(error) => error.fmt(formatter),
            Self::Disk(error) => error.fmt(formatter),
            Self::Differs => formatter.write_str("the provider says something else of the person"),
        }
    }
}

impl std::error::Error for NotTold {}

impl From<ProviderError> for NotTold {
    fn from(error: ProviderError) -> Self {
        Self::Provider(error)
    }
}

impl From<DiskError> for NotTold {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

/// What telling the provider needs.
pub struct Telling<'a> {
    /// The provider.
    pub provider: &'a dyn IdentityProvider,
    /// The clients of the installation.
    pub clients: &'a Clients,
    /// The codes that are open.
    pub codes: &'a mut Codes,
    /// The clock.
    pub clock: &'a dyn Clock,
}

/// The groups of `account` that are not of `ornis`: they are kept (ACS-1.9).
fn foreign(account: &Account) -> Vec<String> {
    let groups = account.groups.iter();
    groups
        .filter(|name| Assignment::of_group(name).is_none())
        .cloned()
        .collect()
}

impl Telling<'_> {
    /// Bring the provider to what the record says of `person`. One that cannot be brought to it leaves its group: it would
    /// have there what nobody gave it (ACS-1.10).
    pub fn tell(&mut self, person: &Person) -> Result<(), NotTold> {
        let told = self.tell_all(person);
        if told.is_err_and(NotTold::is_of_the_person) && !person.is_removed {
            // What fails here too is tried again with the rest.
            let _left = self.leave(person);
        }
        told
    }

    /// Take `person` out of every group of `ornis`, and end its sessions, if it is in one.
    fn leave(&self, person: &Person) -> Result<(), NotTold> {
        let account = self.provider.account(&person.subject)?;
        let account = account.filter(|account| account.groups.iter().any(|name| Assignment::of_group(name).is_some()));
        if let Some(account) = account {
            self.provider.set_groups(&person.subject, &foreign(&account))?;
            self.provider.end_sessions(&person.subject)?;
        }
        Ok(())
    }

    fn observe(&self, person: &Person) -> Result<ObservedPerson, NotTold> {
        let observed = observe((self.provider, self.clients), person.subject.clone(), None)?;
        Ok(observed.ok_or(ProviderError::Missing)?)
    }

    /// Whether what the provider says of `person` now lets it enter a group.
    fn may_enter(&self, person: &Person) -> Result<(), NotTold> {
        let observed = self.observe(person)?;
        may_enter(&observed, self.clients).then_some(()).ok_or(NotTold::Differs)
    }

    /// Remove `subject`: with the person every code of it ends.
    fn remove(&mut self, subject: &Subject) -> Result<(), NotTold> {
        self.provider.remove(subject)?;
        for code in self.codes.of(subject) {
            self.codes.forget(&code.code)?;
        }
        Ok(())
    }

    fn tell_all(&mut self, person: &Person) -> Result<(), NotTold> {
        let subject = &person.subject;
        let owed = person.pending.clone().unwrap_or_default();
        if person.is_removed {
            return self.remove(subject);
        }
        if owed.makes {
            self.provider.create(&new_account(person))?;
        }
        let account = self.provider.account(subject)?.ok_or(ProviderError::Missing)?;
        for passkey in &owed.passkeys {
            self.provider.remove_passkey(subject, passkey)?;
        }
        let others = foreign(&account);
        let is_out = others.len() == account.groups.len() && !account.is_deactivated && !person.is_deactivated;
        if person.differs && is_out {
            // It was told before: until the provider agrees nothing more is done, nor its sessions ended each minute.
            self.void_codes(person)?;
            self.may_enter(person)?;
        }
        if owed.closes || (owed.renews && account.is_deactivated) {
            self.provider.set_groups(subject, &others)?;
            self.provider.end_sessions(subject)?;
        }
        // A code gives a session, so none is open when the person enters its group (IDP-4.5).
        let mut asleep = self.void_codes(person)?;
        if person.is_deactivated {
            self.provider.set_active(subject, false)?;
            return Ok(self.provider.end_sessions(subject)?);
        }
        if owed.renews || account.is_deactivated {
            self.wake(person, &account, asleep)?;
        }
        if asleep {
            asleep = self.void_codes(person)?;
            self.provider.end_sessions(subject)?;
        }
        if asleep {
            return Err(NotTold::Differs);
        }
        let own = person.group().map(Assignment::group);
        if own.is_some() {
            self.may_enter(person)?;
        }
        self.provider
            .set_groups(subject, &[others, own.into_iter().collect()].concat())?;
        self.check(person)
    }

    /// Deactivate `person`, unless it already is, and activate it again: only that gives every module a
    /// notice (ACS-4.1, 2). `asleep` says that one of its codes works again with it, so it wakes in no group.
    fn wake(&self, person: &Person, account: &Account, asleep: bool) -> Result<(), NotTold> {
        let subject = &person.subject;
        if !account.is_deactivated {
            self.provider.set_active(subject, false)?;
        }
        // A refresh token of before would work again with the person (ACS-4.1, 3).
        self.provider.end_sessions(subject)?;
        if asleep {
            self.provider.set_groups(subject, &foreign(account))?;
        }
        Ok(self.provider.set_active(subject, true)?)
    }

    /// Void every code of `person`; whether one is left that works only once the person is activated.
    fn void_codes(&mut self, person: &Person) -> Result<bool, NotTold> {
        let mut asleep = false;
        for code in self.codes.of(&person.subject) {
            asleep |= self.void(&code)? == Voided::Deactivated;
        }
        Ok(asleep)
    }

    /// Void `code`. One that ended by itself is kept, because it works again when the clock goes back.
    pub fn void(&mut self, code: &OpenCode) -> Result<Voided, NotTold> {
        let voided = self.provider.void_code(&code.code)?;
        let is_gone = match voided {
            Voided::Done => true,
            Voided::NotTaken => self.clock.now() < code.expires,
            Voided::Deactivated => false,
        };
        if is_gone {
            self.codes.forget(&code.code)?;
        }
        Ok(voided)
    }

    /// The check of ACS-1.10 for one person.
    fn check(&self, person: &Person) -> Result<(), NotTold> {
        let observed = self.observe(person)?;
        agrees(person, &observed, self.clients)
            .then_some(())
            .ok_or(NotTold::Differs)
    }
}

/// The account of `person`, which the provider does not have yet.
fn new_account(person: &Person) -> NewAccount {
    NewAccount {
        subject: person.subject.clone(),
        user_name: person.user_name.clone(),
        name: person.name.clone(),
        mail: person.mail.clone(),
    }
}

/// What the provider says of a person now, with the claims of the token that it would receive in each client. `known` is
/// its account, when it was just read.
pub fn observe(
    (provider, clients): (&dyn IdentityProvider, &Clients),
    subject: Subject,
    known: Option<Account>,
) -> Result<Option<ObservedPerson>, ProviderError> {
    let account = match known {
        Some(account) => Some(account),
        None => provider.account(&subject)?,
    };
    let Some(account) = account else { return Ok(None) };
    let mut scopes = BTreeMap::new();
    for client in clients.identifiers() {
        let carried = provider.scopes(&subject, &client)?;
        scopes.insert(client, carried);
    }
    Ok(Some(ObservedPerson {
        subject,
        is_deactivated: account.is_deactivated,
        is_provider_administrator: account.is_provider_administrator,
        has_own_scopes: account.has_own_scopes,
        groups: account.groups,
        scopes,
    }))
}

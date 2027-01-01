//! The people of the installation (ACS): what an administrator, an invited person and the time change, one at a
//! time, each on the disk, told to the provider and recorded.

use crate::identity::codes::{Codes, OpenCode};
use crate::identity::people_file::PeopleFile;
use crate::identity::telling::{NotTold, Telling};
use crate::not_wanted::WithoutSecondPasskey;
use ornis_access::{Clients, ConfirmationRequired, People, Person, Refused, Subject};
use ornis_clock::Clock;
use ornis_durable::DiskError;
use ornis_findings::Code;
use ornis_identity::{IdentityProvider, ProviderError, Voided};
use ornis_one_time_link::{Kept, LinkError, Links};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, Target, TargetMember};
use ornis_task::{Engine, TaskError};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Why a change of the people was not done. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeopleError {
    /// Who asks is not an administrator now, or the provider did not say that it is.
    NotAllowed,
    /// The rules refuse it.
    Refused(Refused),
    /// It needs a fresh sign-in (ACS-3.5).
    Confirmation(ConfirmationRequired),
    /// The task did not do it: another one runs, or the disk failed.
    Task(TaskError),
    /// The link does not work.
    Link(LinkError),
    /// The provider did not do what it needs.
    Provider(ProviderError),
    /// The disk failed.
    Disk(DiskError),
    /// The source of randomness failed.
    Randomness,
}

impl PeopleError {
    /// The code of the registry shown beside its text, when it has one.
    pub fn code(&self) -> Option<Code> {
        match self {
            Self::Refused(refused) => refused.code(),
            Self::Confirmation(required) => Some(required.code()),
            Self::Link(error) => error.code(),
            Self::Task(TaskError::Busy(_) | TaskError::Held) => Some(Code::TaskRunning),
            Self::NotAllowed | Self::Task(_) | Self::Provider(_) | Self::Disk(_) | Self::Randomness => None,
        }
    }
}

impl fmt::Display for PeopleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAllowed => formatter.write_str("only an administrator may do it"),
            Self::Refused(error) => error.fmt(formatter),
            Self::Confirmation(error) => error.fmt(formatter),
            Self::Task(error) => error.fmt(formatter),
            Self::Link(error) => error.fmt(formatter),
            Self::Provider(error) => error.fmt(formatter),
            Self::Disk(error) => error.fmt(formatter),
            Self::Randomness => formatter.write_str("the source of randomness failed"),
        }
    }
}

impl std::error::Error for PeopleError {}

impl From<Refused> for PeopleError {
    fn from(error: Refused) -> Self {
        Self::Refused(error)
    }
}

impl From<LinkError> for PeopleError {
    fn from(error: LinkError) -> Self {
        Self::Link(error)
    }
}

impl From<ProviderError> for PeopleError {
    fn from(error: ProviderError) -> Self {
        Self::Provider(error)
    }
}

impl From<DiskError> for PeopleError {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

impl From<ConfirmationRequired> for PeopleError {
    fn from(error: ConfirmationRequired) -> Self {
        Self::Confirmation(error)
    }
}

impl From<TaskError> for PeopleError {
    fn from(error: TaskError) -> Self {
        Self::Task(error)
    }
}

/// What the people and their tasks share.
#[derive(Clone)]
pub struct Shared {
    /// The people.
    pub file: PeopleFile,
    /// The codes that are open.
    pub codes: Arc<Mutex<Codes>>,
    /// The provider.
    pub provider: Arc<dyn IdentityProvider>,
    /// The clients that the groups of `ornis` may use, as the preparation left them, and what each asks for (ACS-1.11).
    pub clients: Arc<Clients>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
}

impl Shared {
    /// Tell the provider everything that it still has to be told of `subject`.
    pub fn tell(&self, subject: &Subject) -> Result<(), NotTold> {
        let Some(person) = self.file.person(subject).filter(|person| person.pending.is_some()) else {
            return Ok(());
        };
        let told = self.telling(|telling| telling.tell(&person));
        if told.is_err_and(NotTold::is_of_the_person) {
            // From now on it is a difference that administrators read (ACS-1.10).
            self.file.change(|people| people.differs(subject, true))?;
        }
        told?;
        // It may just have been marked: what was told is the same.
        let told = Person {
            differs: self.file.person(subject).is_some_and(|person| person.differs),
            ..person
        };
        Ok(self.file.change(|people| people.settled(&told))?)
    }

    /// Void `code` (IDP-8.5).
    pub fn void(&self, code: &OpenCode) -> Result<Voided, NotTold> {
        self.telling(|telling| telling.void(code))
    }

    fn telling<T>(&self, tell: impl FnOnce(&mut Telling<'_>) -> T) -> T {
        let mut codes = self.codes.lock().unwrap_or_else(PoisonError::into_inner);
        tell(&mut Telling {
            provider: self.provider.as_ref(),
            clients: self.clients.as_ref(),
            codes: &mut codes,
            clock: self.clock.as_ref(),
        })
    }
}

/// The people of one installation.
pub struct PeopleService {
    pub(super) shared: Shared,
    pub(super) links: Mutex<Links>,
    pub(super) engine: Engine,
    pub(super) randomness: Arc<dyn Randomness + Send + Sync>,
    /// Who does not want a second passkey.
    pub(super) without_second_passkey: Mutex<WithoutSecondPasskey>,
    /// One change at a time, also of those that are no task.
    turn: Mutex<()>,
    /// The mail addresses of the persons who were removed since the start: each is told of it (ACS-3.7).
    departed: Mutex<BTreeMap<Subject, String>>,
}

impl PeopleService {
    /// The people of `shared` and `links`, whose tasks `engine` runs.
    pub fn new(shared: Shared, links: Links, engine: Engine, randomness: Arc<dyn Randomness + Send + Sync>) -> Self {
        Self {
            shared,
            links: Mutex::new(links),
            engine,
            randomness,
            without_second_passkey: Mutex::default(),
            turn: Mutex::new(()),
            departed: Mutex::default(),
        }
    }

    /// What the people and their tasks share.
    pub const fn shared(&self) -> &Shared {
        &self.shared
    }

    /// Everybody now.
    pub fn people(&self) -> People {
        self.shared.file.now()
    }

    pub(super) fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn links(&self) -> MutexGuard<'_, Links> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The last link that was made for `subject`, whatever became of it: what is kept of it opens nothing (ACS-6.2).
    pub fn last_link(&self, subject: &Subject) -> Option<Kept> {
        let links = self.links();
        let mut all = links.all().iter().rev();
        all.find(|link| link.subject.as_deref() == Some(subject.as_str()))
            .cloned()
    }

    pub(super) fn codes(&self) -> MutexGuard<'_, Codes> {
        self.shared.codes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn person(&self, subject: &Subject) -> Result<Person, PeopleError> {
        self.shared.file.person(subject).ok_or(Refused::Person.into())
    }

    /// The person `subject` as the record names it.
    pub(super) fn target(&self, subject: &Subject) -> Target {
        Target::new()
            .with(TargetMember::Issuer, self.people().issuer())
            .with(TargetMember::Subject, subject.as_str())
    }

    /// The same with the role that it has, which says whether the others have to know (ACS-3.7).
    pub(super) fn target_with_role(&self, subject: &Subject) -> Result<Target, PeopleError> {
        let role = self.person(subject)?.role;
        Ok(self.target(subject).with(TargetMember::Role, role.key()))
    }

    fn departed(&self) -> MutexGuard<'_, BTreeMap<Subject, String>> {
        self.departed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remember the mail address of `subject`, who is about to be removed.
    pub(super) fn remember_address(&self, subject: &Subject) {
        let mail = self.shared.file.person(subject).and_then(|person| person.mail);
        self.departed().extend(mail.map(|mail| (subject.clone(), mail)));
    }

    /// The mail address of the person `subject`, also of one that was removed since the start.
    pub fn address_of(&self, subject: &str) -> Option<String> {
        let subject = Subject::try_from(subject.to_owned()).ok()?;
        let known = self.shared.file.person(&subject).and_then(|person| person.mail);
        known.or_else(|| self.departed().get(&subject).cloned())
    }

    /// `subject` as the author of a change.
    pub(super) fn actor(&self, subject: &Subject) -> Actor {
        Actor::Person {
            issuer: self.people().issuer().to_owned(),
            subject: subject.as_str().to_owned(),
        }
    }

    /// Record a change that is no task.
    pub(super) fn record(&self, actor: Actor, action: Action, target: Target) -> Result<(), PeopleError> {
        let task = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| PeopleError::Randomness)?;
        let mut record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = NewEntry {
            actor,
            action,
            target,
            task,
        };
        let written = record.append(self.shared.clock.as_ref(), entry);
        written.map_err(|error| PeopleError::Disk(error.0))
    }

    /// Whether `subject` is an administrator at this instant, by the record and by what the provider says of it now (ADM-1.4).
    pub fn is_administrator_now(&self, subject: &Subject) -> Result<bool, PeopleError> {
        match self.require_administrator(subject) {
            Ok(()) => Ok(true),
            Err(PeopleError::NotAllowed) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Refuse who is not an administrator at this instant (ADM-1.4): by the record, and by what the
    /// provider says of it now.
    pub(super) fn require_administrator(&self, subject: &Subject) -> Result<(), PeopleError> {
        let person = self.person(subject).map_err(|_| PeopleError::NotAllowed)?;
        let is_one = person.is_active_administrator(self.people().issuer()) && person.pending.is_none();
        let account = self.shared.provider.account(subject)?;
        let group = person.group().map(ornis_access::Assignment::group);
        let agrees = account.is_some_and(|account| {
            !account.is_deactivated && group.is_some_and(|group| account.groups.contains(&group))
        });
        (is_one && agrees).then_some(()).ok_or(PeopleError::NotAllowed)
    }
}

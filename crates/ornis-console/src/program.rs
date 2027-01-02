//! The one interface of the program behind the console (ARC-2.2): who a person is, and what each operation does.

use crate::problem::Refusal;
use crate::sessions::SessionKey;
use ornis_access::{FreshSignIn, ProductRole};
use ornis_catalog::Language;
use ornis_random::TaskIdentifier;
use serde_json::Value;
use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Who is signed in.
#[derive(Clone, PartialEq, Eq)]
pub struct Person {
    /// The issuer of its identity (ACS-1.3).
    pub issuer: String,
    /// The subject that this issuer gave it.
    pub subject: String,
    /// Its name, only to be shown.
    pub name: String,
    /// Its roles, as they were read the last time.
    pub roles: Vec<ProductRole>,
    /// The session of the provider that its token names (`sid`).
    pub session: Option<String>,
    /// What its program keeps of its session, such as the tokens of its provider: only here, and only while the session lasts.
    pub held: Option<Held>,
}

impl fmt::Debug for Person {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Person({})", self.subject)
    }
}

/// Something that a program keeps with a session. The console never looks at it.
#[derive(Clone)]
pub struct Held(Arc<dyn Any + Send + Sync>);

impl Held {
    /// Keep `value`.
    pub fn new(value: impl Any + Send + Sync) -> Self {
        Self(Arc::new(value))
    }

    /// What is kept, when it is a `T`.
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref()
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Held {}

/// Why the roles of a person are read again (ADM-1.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// It reads: what `ornis` already knows is enough.
    Reading,
    /// It changes something: the provider is asked.
    Changing,
}

/// A sign-in that begins.
pub struct Begun<T> {
    /// Where the browser goes.
    pub address: String,
    /// What the return has to say in `state`: the console compares it before anybody is asked.
    pub state: String,
    /// What the program compares the token with.
    pub attempt: T,
}

/// What came back with a person from the provider.
pub struct Returned<'a> {
    /// The `state` of the address.
    pub state: &'a str,
    /// The `code` of the address.
    pub code: &'a str,
}

/// A sign-in that ended well.
pub struct SignedIn {
    /// Who.
    pub person: Person,
    /// When and how: what a confirmation looks at (ACS-3.5).
    pub sign_in: FreshSignIn,
    /// When its token was given, by the clock of its provider.
    pub issued: SystemTime,
    /// How far the clock of its provider may be behind this one: a sign-in that confirms an order is later than the order.
    pub behind: Duration,
}

impl fmt::Debug for SignedIn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "SignedIn({:?})", self.person)
    }
}

/// The provider did not answer: nothing is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// Why nobody signed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSignedIn {
    /// The return is of another sign-in, or of none that lasts: nothing was asked of the provider.
    OtherReturn,
    /// The provider or the person refused it, or its token is not one for it.
    Refused,
    /// The provider does not answer.
    Unavailable,
}

impl NotSignedIn {
    /// The word of the log.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OtherReturn => "other-return",
            Self::Refused => "refused",
            Self::Unavailable => "unavailable",
        }
    }
}

/// What the console says of the installation to whoever signed in (`Session` of the document).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// The name of the organization.
    pub organization: String,
    /// The name of the network of the computer, when the system gives one.
    pub network: Option<String>,
    /// The address of Ceyx.
    pub dashboards: String,
}

/// One request of an operation, whose session, permission and origin were already checked.
#[derive(Clone)]
pub struct Call {
    /// The operation, by its name in the document.
    pub operation: String,
    /// The values of its path.
    pub path: BTreeMap<String, String>,
    /// What its address says after `?`, only the names of the document.
    pub query: BTreeMap<String, String>,
    /// Its body.
    pub body: Option<Value>,
    /// Who asks.
    pub person: Person,
    /// The session that asks: what is kept for one is of no other, also of the same person.
    pub session: SessionKey,
    /// The code of the language of its session.
    pub language: String,
    /// The identifier of the request (ARC-4.1).
    pub identifier: TaskIdentifier,
}

impl fmt::Debug for Call {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A body may hold a recovery key (PRI-6).
        write!(formatter, "Call({} of {:?})", self.operation, self.person)
    }
}

impl Call {
    /// The value `name` of its path; empty when it has none.
    pub fn value(&self, name: &str) -> &str {
        self.path.get(name).map_or("", String::as_str)
    }
}

/// What a fresh sign-in gives to the order that waited for it (ADM-1.8).
#[derive(Clone, Debug)]
pub struct Fresh {
    /// The sign-in, of the same person and later than the order.
    pub sign_in: FreshSignIn,
    /// When the order was given.
    pub asked: SystemTime,
}

/// What an operation gives when it is done.
#[derive(Clone, Default)]
pub struct Given {
    /// Its answer, as the document writes it; none for one that answers nothing.
    pub body: Option<Value>,
    /// The task that it began, whose state is `body`.
    pub task: Option<String>,
    /// Whether `body` is shown once and never again: a one-time link (`link`) or a new recovery key (`recovery_key`).
    pub once: Option<&'static str>,
    /// The words that the text of what was done needs (`Confirmed.parameters`).
    pub parameters: BTreeMap<String, String>,
    /// What the person has to read of what was done (`Confirmed.notes`).
    pub notes: Vec<Value>,
}

impl fmt::Debug for Given {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Given({:?})", self.task)
    }
}

impl Given {
    /// The answer `body` of one that only reads.
    pub fn read(body: Value) -> Self {
        Self {
            body: Some(body),
            ..Self::default()
        }
    }

    /// The task `task` that began, whose state is now `body`.
    pub fn task(task: String, body: Value) -> Self {
        Self {
            body: Some(body),
            task: Some(task),
            ..Self::default()
        }
    }
}

/// The program behind the console. Each call may wait for a disk or for a provider: none runs where the connections are.
pub trait Program: Send + Sync + 'static {
    /// What ties the token of a sign-in to its beginning: its `nonce` and its PKCE.
    type Attempt: Send + 'static;

    /// Where the browser goes to sign in, and what its return is compared with. `fresh` is who confirms an order: then the
    /// person has to sign in again whatever session it has, and the program first ends the one of the provider (ACS-3.5).
    fn begin(&self, fresh: Option<&Person>) -> Result<Begun<Self::Attempt>, Unavailable>;

    /// Who signed in, when `returned` is the return of `attempt`.
    fn finish(&self, attempt: Self::Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn>;

    /// `person` as it is now, with its roles; `None` when its session ends (ADM-1.4).
    fn look(&self, person: &Person, why: Look) -> Result<Option<Person>, Unavailable>;

    /// The refusal of every change while the program does a task that nothing may follow: that task (ADM-7.1).
    fn busy(&self) -> Option<Refusal> {
        None
    }

    /// Whether the task that nothing may follow waits for `operation`, and `session` is the one that answers it (BKP-5.6). Nobody can
    /// be asked for the role of its person then: it is the one of its last request (ADM-1.4).
    fn is_answer(&self, _operation: &str, _session: SessionKey) -> bool {
        false
    }

    /// End the session of the provider of `person`, who signed out. The address where its browser has to go for that, when
    /// `ornis` cannot do it alone (ADM-2.6).
    fn leave(&self, person: &Person) -> Option<String>;

    /// What every session says of the installation.
    fn facts(&self) -> Facts;

    /// The language of the installation.
    fn language(&self) -> Language;

    /// Whether `call`, of an operation that may need a fresh sign-in, needs one.
    fn needs_confirmation(&self, call: &Call) -> Result<bool, Refusal>;

    /// Do `call`. One that needs a fresh sign-in comes only with it.
    fn answer(&self, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal>;

    /// The task `task` as `person` sees it in its `session` (`Task` of the document); `None` when nobody knows it.
    fn task(&self, task: &str, seen_by: (&Person, SessionKey)) -> Option<Value>;

    /// Write in the log how the request `identifier` of `operation` ended (ARC-4.1).
    fn log(&self, identifier: TaskIdentifier, operation: &str, outcome: &str);
}

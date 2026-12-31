//! The one interface of the program behind the console (ARC-2.2): who a person is, and what each operation does.

use crate::problem::Refusal;
use ornis_access::{FreshSignIn, ProductRole};
use ornis_random::TaskIdentifier;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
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
    /// When what its token says ends, on the monotonic clock; `None` for one whose roles are always known (ACS-4.2).
    pub until: Option<Duration>,
}

impl fmt::Debug for Person {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Person({})", self.subject)
    }
}

/// Why the roles of a person are read again (ADM-1.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// It reads: what `ornis` already knows is enough.
    Reading,
    /// It changes something: the provider is asked.
    Changing,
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
}

/// The provider did not answer: nothing is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// The return of a sign-in is refused, or the provider does not answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotSignedIn;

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
    /// What ties the return of a sign-in to its beginning: its `state`, its `nonce` and its PKCE.
    type Attempt: Send + 'static;

    /// Where the browser goes to sign in, and what its return is compared with. `fresh` is who confirms an order: then the
    /// person has to sign in again whatever session it has, and the program first ends the one of the provider (ACS-3.5).
    fn begin(&self, fresh: Option<&Person>) -> Result<(String, Self::Attempt), Unavailable>;

    /// Who signed in, when `returned` is the return of `attempt`.
    fn finish(&self, attempt: Self::Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn>;

    /// `person` as it is now, with its roles; `None` when its session ends (ADM-1.4).
    fn look(&self, person: &Person, why: Look) -> Result<Option<Person>, Unavailable>;

    /// End the session of the provider of `person`, who signed out. The address where its browser has to go for that, when
    /// `ornis` cannot do it alone (ADM-2.6).
    fn leave(&self, person: &Person) -> Option<String>;

    /// What every session says of the installation.
    fn facts(&self) -> Facts;

    /// The code of the language of the installation, such as `es`.
    fn language(&self) -> String;

    /// Whether `call`, of an operation that may need a fresh sign-in, needs one.
    fn needs_confirmation(&self, call: &Call) -> Result<bool, Refusal>;

    /// Do `call`. One that needs a fresh sign-in comes only with it.
    fn answer(&self, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal>;

    /// The task `task` as `person` sees it (`Task` of the document); `None` when nobody knows it.
    fn task(&self, task: &str, person: &Person) -> Option<Value>;

    /// Write in the log how the request `identifier` of `operation` ended (ARC-4.1).
    fn log(&self, identifier: TaskIdentifier, operation: &str, outcome: &str);
}

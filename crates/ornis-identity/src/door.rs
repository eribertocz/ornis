//! The door to the bundled provider: what `ornis` asks of it while the installation works (IDP-4.8), and
//! what it writes in a preparation (IDP-4.4).

use crate::plan::Plan;
use crate::secret::Secret;
use ornis_access::{ObservedGroup, ObservedPasskey, ObservedScopes, Subject};
use std::fmt;
use std::time::{Duration, SystemTime};

/// Why the provider did not do what was asked. Only [`ProviderError::Missing`] and
/// [`ProviderError::Refused`] are answers of the provider; with any other nobody knows what it did, so the
/// call is made again and never supposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderError {
    /// It did not answer, or not in time.
    Unreachable,
    /// It answered that it has no such person, group or passkey.
    Missing,
    /// It refused the call, with this status of HTTP.
    Refused(u16),
    /// It answered something that is not what the call gives.
    Unintelligible,
    /// The source of randomness failed: nothing was asked.
    Randomness,
}

impl fmt::Display for ProviderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable => formatter.write_str("the provider does not answer"),
            Self::Missing => formatter.write_str("the provider has no such person, group or passkey"),
            Self::Refused(status) => write!(formatter, "the provider refused the call with {status}"),
            Self::Unintelligible => formatter.write_str("the answer of the provider is not what the call gives"),
            Self::Randomness => formatter.write_str("the source of randomness failed"),
        }
    }
}

impl std::error::Error for ProviderError {}

/// What a call gives.
pub type Answered<T> = Result<T, ProviderError>;

/// A person as the provider has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// Its subject.
    pub subject: Subject,
    /// Its user name.
    pub user_name: String,
    /// Whether it cannot sign in.
    pub is_deactivated: bool,
    /// Whether it administers the provider (IDP-4.9).
    pub is_provider_administrator: bool,
    /// Whether it has a claim of scopes of its own, which hides that of its group (ACS-1.9).
    pub has_own_scopes: bool,
    /// The names of its groups.
    pub groups: Vec<String>,
}

/// A person to be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewAccount {
    /// The subject that it will have, drawn before the call, so that the same call again makes nobody else.
    pub subject: Subject,
    /// Its user name (ACS-6.6).
    pub user_name: String,
    /// Its name.
    pub name: String,
    /// Its mail address. It never counts as proved (IDP-4.7).
    pub mail: Option<String>,
}

/// What came of voiding a login code (IDP-8.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voided {
    /// It was open, and nobody can use it now.
    Done,
    /// The provider does not take it: it was used, or its time ended.
    NotTaken,
    /// The person is deactivated: the code still works once it is activated.
    Deactivated,
}

/// Something that the log of the provider says of a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Its identifier in the log.
    pub identifier: String,
    /// What happened.
    pub kind: EventKind,
    /// Who it is about.
    pub subject: Subject,
    /// When it happened, to the second.
    pub instant: SystemTime,
}

/// The events that `ornis` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// The person has one more passkey (IDP-4.11).
    PasskeyAdded,
    /// The person signed in with a passkey (ACS-3.8).
    SignedIn,
}

/// The bundled provider while the installation works. Each call has a limit of time, and each may be
/// made again: it brings the same end.
pub trait IdentityProvider: Send + Sync {
    /// Whether its page of the first administrator is closed (IDP-4.10).
    fn is_closed(&self) -> Answered<bool>;

    /// Every person, but the one that closes that page.
    fn accounts(&self) -> Answered<Vec<Account>>;

    /// The person `subject`, or `None` when it has no such one.
    fn account(&self, subject: &Subject) -> Answered<Option<Account>>;

    /// Make `account`, active and in no group.
    fn create(&self, account: &NewAccount) -> Answered<()>;

    /// Remove `subject`, whose sessions and refresh tokens end. One that is not there is removed.
    fn remove(&self, subject: &Subject) -> Answered<()>;

    /// Deactivate `subject`, whose sessions and refresh tokens end, or activate it.
    fn set_active(&self, subject: &Subject, is_active: bool) -> Answered<()>;

    /// Put `subject` in exactly these groups, by their names.
    fn set_groups(&self, subject: &Subject, groups: &[String]) -> Answered<()>;

    /// End every session of `subject` and revoke its refresh tokens. Who is not there has none.
    fn end_sessions(&self, subject: &Subject) -> Answered<()>;

    /// End the session `session` of `subject`. One that is not there has ended.
    fn end_session(&self, subject: &Subject, session: &str) -> Answered<()>;

    /// The passkeys of `subject`.
    fn passkeys(&self, subject: &Subject) -> Answered<Vec<ObservedPasskey>>;

    /// Remove the passkey `passkey` of `subject`. One that is not there is removed.
    fn remove_passkey(&self, subject: &Subject, passkey: &str) -> Answered<()>;

    /// A code that opens one session of `subject` within `lifetime`.
    fn login_code(&self, subject: &Subject, lifetime: Duration) -> Answered<Secret>;

    /// Use `code` so that nobody else can, and end the session that this opens.
    fn void_code(&self, code: &Secret) -> Answered<Voided>;

    /// The scopes that the access token of `subject` would carry in the client `client`; `None` when that
    /// client gives it no token (ACS-1.10).
    fn scopes(&self, subject: &Subject, client: &str) -> Answered<Option<ObservedScopes>>;

    /// Every group, with its claims and its clients.
    fn groups(&self) -> Answered<Vec<ObservedGroup>>;

    /// The events of the log since `since`, that second included.
    fn events(&self, kind: EventKind, since: SystemTime) -> Answered<Vec<Event>>;
}

/// Which secret of a client stays, of those that a rotation left it with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhichSecret {
    /// The one that it has had for longest.
    Earliest,
    /// The one that it received last.
    Latest,
}

/// The bundled provider in a preparation (IDP-4.4): it answers only this computer, and its administration
/// key lives as long as the preparation.
pub trait Preparation: Send + Sync {
    /// Close the page of the first administrator alone, with the person that does it (IDP-4.10).
    fn close(&self) -> Answered<()>;

    /// Give the client `client` the secret `secret` beside the one that it has: both work (SEC-5.3). It is asked for each client
    /// once in a rotation, and [`Preparation::keep_secret`] ends it either way.
    fn add_secret(&self, client: &str, secret: &Secret) -> Answered<()>;

    /// Take every secret of `client` away but one. The same again changes nothing.
    fn keep_secret(&self, client: &str, kept: WhichSecret) -> Answered<()>;

    /// Whether the provider takes `secret` as that of `client`. It gives no token.
    fn takes_secret(&self, client: &str, secret: &Secret) -> Answered<bool>;

    /// Close the page of the first administrator, and then write the groups, the interfaces and the clients
    /// of `plan`. It may be run again, also after a cut: it finds what is there and brings the same end.
    fn prepare(&self, plan: &Plan) -> Answered<()>;
}

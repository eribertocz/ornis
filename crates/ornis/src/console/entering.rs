//! Who uses the console (IDP-7.1, ADM-1.3): a person of the bundled provider, whose role is in the record of `ornis`, or one of
//! the company, whose groups its token says. Both are behind one interface (ARC-2.2).

use crate::identity::{Asker, Authorized, Confirmed, PeopleError, PeopleService};
use ornis_access::{ConfirmedAction, ProductRole, Subject};
use ornis_clock::Clock;
use ornis_configuration::HttpsAddress;
use ornis_console::{Fresh, Held, Look, NotSignedIn, Person, Refusal, Returned, SignedIn, Unavailable};
use ornis_identity::exchange::{LocalProvider, Request};
use ornis_identity::{
    Attempt, Discovered, Granted, Identity, NotRecognized, RelyingParty, SignInError, TokenRefused, bundled,
};
use ornis_random::Randomness;
use ornis_task::TaskError;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// Why nobody is told more of an error of the people: the person reads its code. `busy` is the task that runs now.
pub(super) fn refusal_of(error: &PeopleError, busy: impl FnOnce() -> Refusal) -> Refusal {
    let code = error.code().map(|code| code.as_str());
    match error {
        PeopleError::NotAllowed => Refusal::not_allowed(),
        PeopleError::Confirmation(_) => Refusal::unconfirmed(),
        PeopleError::Refused(_) if code.is_none() => Refusal::absent(),
        PeopleError::Refused(_) | PeopleError::Link(_) => {
            let refusal = Refusal::new(409);
            code.map_or(refusal.clone(), |code| refusal.with_code(code))
        }
        PeopleError::Task(TaskError::Busy(_) | TaskError::Held) => busy(),
        _ => Refusal::failed(),
    }
}

/// Who signs persons in, and what `ornis` knows of them.
pub trait Entrance: Send + Sync {
    /// Where the browser goes for `attempt`, which `fresh` confirms.
    fn begin(&self, attempt: &Attempt, fresh: Option<&Person>) -> Result<String, Unavailable>;

    /// Who signed in.
    fn finish(&self, attempt: &Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn>;

    /// The person as it is now (ADM-1.4).
    fn look(&self, person: &Person, why: Look) -> Result<Option<Person>, Unavailable>;

    /// End the session of the provider; the address where the browser goes for it, when that is the only way.
    fn leave(&self, person: &Person) -> Option<String>;

    /// The name of the person (`issuer`, `subject`), when it is known, also of one that was removed.
    fn name_of(&self, issuer: &str, subject: &str) -> Option<String>;

    /// The persons that can sign in, and the administrators among them; `None` when only their provider knows them.
    fn count(&self) -> Option<(usize, usize)>;

    /// Take `fresh` as the confirmation of `action`, which is on nobody, by `person` (ACS-3.5).
    fn authorize(&self, action: ConfirmedAction, person: &Person, fresh: &Fresh) -> Result<Authorized, Refusal>;

    /// The people of the bundled provider, whose roles `ornis` manages.
    fn people(&self) -> Option<&Arc<PeopleService>> {
        None
    }
}

/// The console as the client of a provider, which is asked for its document once, and again when it does not work.
pub(super) struct Party {
    pub client: String,
    pub returns: String,
    groups_claim: String,
    known: Mutex<Option<Discovered>>,
    /// When its document was forgotten because of an answer that may only be of a wrong return.
    doubted: Mutex<Option<SystemTime>>,
}

/// How often such an answer makes the document be asked for again: anybody can cause one.
const DOUBTS: Duration = Duration::from_secs(60);

/// Whether what is known of a provider may be old after `error`: it does not answer or its keys are others, or, with `is_due`, its
/// key changed without another name, or the address of its tokens moved.
const fn is_stale(error: SignInError, is_due: bool) -> bool {
    match error {
        SignInError::OtherState => false,
        SignInError::Unreachable | SignInError::Token(TokenRefused::UnknownKey) => true,
        SignInError::Refused | SignInError::Token(TokenRefused::Wrong) => is_due,
    }
}

/// Asks a provider for its document.
pub(super) type Discover<'a> = &'a dyn Fn() -> Result<Discovered, NotRecognized>;

impl Party {
    pub fn new(client: String, console: &str) -> Self {
        Self {
            client,
            returns: format!("{console}/signed-in"),
            groups_claim: ornis_access::GROUPS_CLAIM.to_owned(),
            known: Mutex::default(),
            doubted: Mutex::default(),
        }
    }

    fn remember(&self, provider: Option<Discovered>) {
        *self.known.lock().unwrap_or_else(PoisonError::into_inner) = provider;
    }

    /// The console with the provider as `discover` finds it.
    pub fn with(&self, discover: Discover<'_>) -> Result<RelyingParty, Unavailable> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let provider = known.map_or_else(discover, Ok).map_err(|_| Unavailable)?;
        self.remember(Some(provider.clone()));
        Ok(RelyingParty {
            provider,
            client: self.client.clone(),
            secret: None,
            returns: self.returns.clone(),
            groups_claim: self.groups_claim.clone(),
        })
    }

    /// Whether an answer at `now` may be doubted, once in each time.
    fn is_due(&self, now: SystemTime) -> bool {
        let last = *self.doubted.lock().unwrap_or_else(PoisonError::into_inner);
        // A clock that went back doubts at once.
        last.is_none_or(|last| now.duration_since(last).map_or(true, |since| since >= DOUBTS))
    }

    /// What the provider answers at `now` to `ask`.
    pub fn ask(
        &self,
        (discover, now): (Discover<'_>, SystemTime),
        ask: impl FnOnce(&mut RelyingParty) -> Result<Granted, SignInError>,
    ) -> Result<Granted, NotSignedIn> {
        let mut party = self.with(discover).map_err(|_| NotSignedIn::Unavailable)?;
        let granted = ask(&mut party);
        let error = match granted {
            Ok(granted) => {
                self.remember(Some(party.provider));
                return Ok(granted);
            }
            Err(error) => error,
        };
        let is_due = self.is_due(now);
        if is_stale(error, is_due) {
            self.remember(None);
            if !is_stale(error, false) {
                *self.doubted.lock().unwrap_or_else(PoisonError::into_inner) = Some(now);
            }
        }
        Err(match error {
            SignInError::OtherState => NotSignedIn::OtherReturn,
            SignInError::Unreachable => NotSignedIn::Unavailable,
            SignInError::Refused | SignInError::Token(_) => NotSignedIn::Refused,
        })
    }
}

/// The person of `identity`, with these `roles`.
pub(super) fn signed_in(
    identity: Identity,
    name: Option<String>,
    roles: Vec<ProductRole>,
    held: Option<Held>,
    behind: Duration,
) -> SignedIn {
    let subject = identity.sign_in.subject.clone();
    SignedIn {
        person: Person {
            issuer: identity.sign_in.issuer.clone(),
            // A name is only shown (ACS-1.3).
            name: name.or(identity.name).unwrap_or_else(|| subject.clone()),
            subject,
            roles,
            session: identity.session,
            held,
        },
        sign_in: identity.sign_in,
        issued: identity.issued,
        behind,
    }
}

/// The clock of the bundled provider is this one, and a token tells the second.
const A_SECOND: Duration = Duration::from_secs(1);

/// The people of the bundled provider.
pub struct Bundled {
    service: Arc<PeopleService>,
    way: Arc<dyn LocalProvider>,
    issuer: String,
    party: Party,
    clock: Arc<dyn Clock + Send + Sync>,
}

impl Bundled {
    /// Those of `service`, whose provider at the end of `way` is `issuer`, for the console at the address `console`.
    pub fn new(
        service: Arc<PeopleService>,
        way: Arc<dyn LocalProvider>,
        console: &str,
        clock: Arc<dyn Clock + Send + Sync>,
    ) -> Self {
        Self {
            issuer: service.people().issuer().to_owned(),
            party: Party::new(ornis_identity::CONSOLE_CLIENT.to_owned(), console),
            service,
            way,
            clock,
        }
    }

    fn discover(&self) -> Result<Discovered, NotRecognized> {
        bundled(self.way.as_ref(), &self.issuer)
    }

    /// The person of the record of `ornis` that `person` is.
    fn known(&self, issuer: &str, subject: &str) -> Option<ornis_access::Person> {
        let subject = Subject::try_from(subject.to_owned()).ok()?;
        self.service
            .people()
            .person(&subject)
            .filter(|_| issuer == self.issuer)
            .cloned()
    }

    /// The roles that the record gives it now: none while its passkey is not known, it waits or it is deactivated.
    fn roles(known: &ornis_access::Person) -> Vec<ProductRole> {
        known.group().map(|role| role.roles().to_vec()).unwrap_or_default()
    }

    /// End the session of the provider that the token of `person` names.
    fn end(&self, person: &Person) -> Result<(), Unavailable> {
        let subject = Subject::try_from(person.subject.clone()).map_err(|_| Unavailable)?;
        let Some(session) = &person.session else {
            return Ok(());
        };
        let ended = self.service.shared().provider.end_session(&subject, session);
        ended.map_err(|_| Unavailable)
    }
}

impl Entrance for Bundled {
    fn begin(&self, attempt: &Attempt, fresh: Option<&Person>) -> Result<String, Unavailable> {
        let party = self.party.with(&|| self.discover())?;
        // The provider asks for no passkey in the minute after a sign-in: a confirmation is a whole new one (ACS-3.5).
        fresh.map_or(Ok(()), |person| self.end(person))?;
        Ok(party.address(attempt, fresh.is_some()))
    }

    fn finish(&self, attempt: &Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn> {
        let send = |_: &HttpsAddress, request: &Request| self.way.exchange(request);
        let discover = || self.discover();
        let came = (returned.state, Some(returned.code));
        let now = self.clock.now();
        let granted = self
            .party
            .ask((&discover, now), |party| party.finish(attempt, came, &send, now))?;
        let identity = granted.identity;
        let known = self.known(&identity.sign_in.issuer, &identity.sign_in.subject);
        let roles = known.as_ref().map(Self::roles).unwrap_or_default();
        Ok(signed_in(
            identity,
            known.map(|known| known.name),
            roles,
            None,
            A_SECOND,
        ))
    }

    fn look(&self, person: &Person, why: Look) -> Result<Option<Person>, Unavailable> {
        let known = self.known(&person.issuer, &person.subject);
        let is_out = known
            .as_ref()
            .is_some_and(|known| known.is_removed || known.is_deactivated);
        if is_out {
            return Ok(None);
        }
        let mut roles = known.as_ref().map(Self::roles).unwrap_or_default();
        if why == Look::Changing && roles.contains(&ProductRole::Administrator) {
            let subject = Subject::try_from(person.subject.clone()).map_err(|_| Unavailable)?;
            match self.service.is_administrator_now(&subject) {
                Ok(true) => {}
                Ok(false) => roles.retain(|role| *role != ProductRole::Administrator),
                Err(_) => return Err(Unavailable),
            }
        }
        let name = known.map_or_else(|| person.name.clone(), |known| known.name);
        Ok(Some(Person {
            name,
            roles,
            ..person.clone()
        }))
    }

    fn leave(&self, person: &Person) -> Option<String> {
        // One that could not be ended lives as long as the provider says, and is of nobody who has this browser.
        if self.end(person).is_ok() {
            return None;
        }
        self.party.with(&|| self.discover()).ok()?.provider.sign_out
    }

    fn name_of(&self, issuer: &str, subject: &str) -> Option<String> {
        self.known(issuer, subject).map(|known| known.name)
    }

    fn count(&self) -> Option<(usize, usize)> {
        let people = self.service.people();
        let active = people.present().filter(|person| person.group().is_some()).count();
        Some((active, people.active_administrators()))
    }

    fn authorize(&self, action: ConfirmedAction, person: &Person, fresh: &Fresh) -> Result<Authorized, Refusal> {
        let subject = Subject::try_from(person.subject.clone()).map_err(|_| Refusal::unconfirmed())?;
        let confirmed = self
            .service
            .confirm((action, None), &subject, &fresh.sign_in, fresh.asked);
        let confirmed: Confirmed = confirmed.map_err(|error| refusal_of(&error, || Refusal::busy(None)))?;
        let authorized = self.service.authorize(&confirmed, action);
        authorized.map_err(|_| Refusal::unconfirmed())
    }

    fn people(&self) -> Option<&Arc<PeopleService>> {
        Some(&self.service)
    }
}

/// `person` as who asks for a change of the people, with its session alone.
pub(super) fn asker_of(person: &Person) -> Result<Asker, Refusal> {
    let subject = Subject::try_from(person.subject.clone());
    subject.map(Asker::SignedIn).map_err(|_| Refusal::not_allowed())
}

/// A new attempt.
pub(super) fn attempt(randomness: &dyn Randomness) -> Result<Attempt, Unavailable> {
    Attempt::draw(randomness).map_err(|_| Unavailable)
}

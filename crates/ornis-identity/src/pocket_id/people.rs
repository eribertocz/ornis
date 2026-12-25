//! The persons of Pocket ID, as the client `ornis-administration` reaches them (IDP-4.8).

use super::answers::{Code, Entry, Group, Identified, Passkey, Preview, Token, User};
use super::way::{Caller, Way, every_page, read, request};
use super::{GROUPS, of_user};
use crate::door::{Account, Answered, Event, EventKind, IdentityProvider, NewAccount, ProviderError, Voided};
use crate::encoding::{form, percent_encode};
use crate::exchange::{Answer, Request};
use crate::plan::{ADMINISTRATION_CLIENT, ADMINISTRATION_PERMISSIONS, SETUP_PERSON};
use crate::secret::Secret;
use ornis_access::{ObservedGroup, ObservedPasskey, ObservedScopes, Subject};
use ornis_clock::{Lifetime, Monotonic};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// Where the first administrator would be made: 404 once somebody exists (IDP-4.10).
const SETUP: &str = "/api/signup/setup";
/// Where a login code is used.
const CODES: &str = "/api/one-time-access-token";
/// How long before its end an access token of `ornis` is not used any more.
const TOKEN_MARGIN: Duration = Duration::from_secs(60);
/// How many characters a name has at most in each field of the provider.
const FIRST_NAME: usize = 50;

struct Access {
    token: Secret,
    lifetime: Lifetime,
}

/// Where the secret of a client is; `None` before it has one. A preparation may change it while `ornis` runs.
pub type SecretSource = Box<dyn Fn() -> Option<Secret> + Send + Sync>;

/// Pocket ID while the installation works.
pub struct PocketId {
    way: Way,
    /// The secret of [`ADMINISTRATION_CLIENT`], read each time that a token is asked for.
    secret: SecretSource,
    clock: Arc<dyn Monotonic + Send + Sync>,
    access: Mutex<Option<Access>>,
}

impl PocketId {
    /// The provider that `way` reaches, as the client whose secret is `secret`.
    pub fn new(way: Way, secret: Secret, clock: Arc<dyn Monotonic + Send + Sync>) -> Self {
        Self::with(way, Box::new(move || Some(secret.clone())), clock)
    }

    /// The same, whose secret `secret` reads.
    pub fn with(way: Way, secret: SecretSource, clock: Arc<dyn Monotonic + Send + Sync>) -> Self {
        Self {
            way,
            secret,
            clock,
            access: Mutex::new(None),
        }
    }

    /// An access token of `ornis` with its five permissions and no other. `renewed` asks for a new one.
    fn token(&self, renewed: bool) -> Answered<Secret> {
        let mut access = self.access.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(access) = access.as_ref().filter(|_| !renewed)
            && access.lifetime.remaining(self.clock.as_ref()).is_some()
        {
            return Ok(access.token.clone());
        }
        let secret = (self.secret)().ok_or(ProviderError::Refused(401))?;
        let fields = form(&[
            ("grant_type", "client_credentials"),
            ("client_id", ADMINISTRATION_CLIENT),
            ("client_secret", secret.expose()),
            ("resource", &format!("{}/api", self.way.issuer())),
            ("scope", &ADMINISTRATION_PERMISSIONS.join(" ")),
        ]);
        let mut sent = Request {
            method: "POST".to_owned(),
            target: "/api/oidc/token".to_owned(),
            ..Request::default()
        }
        .header("content-type", "application/x-www-form-urlencoded");
        sent.body = fields.into_bytes();
        let answer = self.way.send(&sent)?;
        if answer.status != 200 {
            return Err(ProviderError::Refused(answer.status));
        }
        let given: Token = read(&answer)?;
        let token = Secret::new(given.access_token);
        let length = Duration::from_secs(given.expires_in).saturating_sub(TOKEN_MARGIN);
        *access = Some(Access {
            token: token.clone(),
            lifetime: Lifetime::starting_now(self.clock.as_ref(), length),
        });
        Ok(token)
    }

    /// One call as `ornis`. A token that the provider does not take any more, as after a restore, is
    /// renewed once.
    fn call(&self, method: &str, target: &str, body: Option<&Value>) -> Answered<Answer> {
        let token = self.token(false)?;
        match self.way.call(Caller::Token(&token), method, target, body) {
            Err(ProviderError::Refused(401)) => {
                let token = self.token(true)?;
                self.way.call(Caller::Token(&token), method, target, body)
            }
            answered => answered,
        }
    }

    /// The same for something that ends or goes away: what is not there has ended.
    fn end(&self, target: &str) -> Answered<()> {
        match self.call("DELETE", target, None) {
            Ok(_) | Err(ProviderError::Missing) => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn user(&self, subject: &Subject) -> Answered<Option<User>> {
        match self.call("GET", &of_user(subject.as_str()), None) {
            Ok(answer) => Ok(Some(read(&answer)?)),
            Err(ProviderError::Missing) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn every<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &str,
        is_enough: impl Fn(&[T]) -> bool,
    ) -> Answered<Vec<T>> {
        every_page(path, query, |target| self.call("GET", target, None), is_enough)
    }

    /// The identifiers of the groups `names`, each of which exists.
    fn group_identifiers(&self, names: &[String]) -> Answered<Vec<String>> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let known: Vec<super::answers::GroupName> = self.every(GROUPS, "&sort[column]=name", |_| false)?;
        let identifier = |name: &String| {
            let found = known.iter().find(|group| group.name == *name);
            found.map(|group| group.id.clone()).ok_or(ProviderError::Missing)
        };
        names.iter().map(identifier).collect()
    }
}

/// The body of a new person.
fn new_user(account: &NewAccount) -> Value {
    let first: String = account.name.chars().take(FIRST_NAME).collect();
    json!({
        "id": account.subject.as_str(),
        "username": account.user_name,
        "firstName": first.trim_end(),
        "displayName": account.name,
        "email": account.mail,
        "emailVerified": false,
        "isAdmin": false,
        "disabled": false,
        "userGroupIds": [],
    })
}

/// The cookies that an answer sets, as a browser sends them back.
fn cookies(answer: &Answer) -> Secret {
    let set = answer.headers.iter().filter(|(name, _)| name == "set-cookie");
    let pairs = set.filter_map(|(_, value)| value.split(';').next());
    Secret::new(pairs.collect::<Vec<_>>().join("; "))
}

impl IdentityProvider for PocketId {
    fn is_closed(&self) -> Answered<bool> {
        match self.way.call(Caller::Nobody, "GET", SETUP, None) {
            Err(ProviderError::Missing) => {}
            Ok(_) => return Ok(false),
            Err(error) => return Err(error),
        }
        // Without its person it would open with the last of the others.
        let is_setup = |user: &User| user.username == SETUP_PERSON && user.disabled && !user.is_admin;
        let query = format!("&search={SETUP_PERSON}");
        let found: Vec<User> = self.every(super::USERS, &query, |page: &[User]| page.iter().any(is_setup))?;
        Ok(found.iter().any(is_setup))
    }

    fn accounts(&self) -> Answered<Vec<Account>> {
        let users: Vec<User> = self.every(super::USERS, "&sort[column]=username", |_| false)?;
        let persons = users.into_iter().filter(|user| user.username != SETUP_PERSON);
        persons.map(User::account).collect()
    }

    fn account(&self, subject: &Subject) -> Answered<Option<Account>> {
        self.user(subject)?.map(User::account).transpose()
    }

    fn create(&self, account: &NewAccount) -> Answered<()> {
        // The same call before this one may have made it, without its answer. It is looked for first,
        // because a second person with one identifier is an error 500 of the provider, as if it were busy.
        match self.account(&account.subject)? {
            Some(found) if found.user_name == account.user_name => Ok(()),
            Some(_) => Err(ProviderError::Refused(409)),
            None => self.call("POST", super::USERS, Some(&new_user(account))).map(drop),
        }
    }

    fn remove(&self, subject: &Subject) -> Answered<()> {
        self.end(&of_user(subject.as_str()))
    }

    fn set_active(&self, subject: &Subject, is_active: bool) -> Answered<()> {
        let body = json!({ "disabled": !is_active });
        let answer = self.call("PATCH", &of_user(subject.as_str()), Some(&body))?;
        // The value is compared, not the status: a change that it does not allow also answers 200.
        let user: User = read(&answer)?;
        let is_done = user.disabled != is_active;
        is_done.then_some(()).ok_or(ProviderError::Refused(answer.status))
    }

    fn set_groups(&self, subject: &Subject, groups: &[String]) -> Answered<()> {
        let body = json!({ "userGroupIds": self.group_identifiers(groups)? });
        let target = format!("{}/user-groups", of_user(subject.as_str()));
        let answer = self.call("PUT", &target, Some(&body))?;
        let user: User = read(&answer)?;
        let mut now: Vec<&str> = user.user_groups.iter().map(|group| group.name.as_str()).collect();
        let mut wanted: Vec<&str> = groups.iter().map(String::as_str).collect();
        now.sort_unstable();
        wanted.sort_unstable();
        (now == wanted)
            .then_some(())
            .ok_or(ProviderError::Refused(answer.status))
    }

    fn end_sessions(&self, subject: &Subject) -> Answered<()> {
        self.call("DELETE", &format!("{}/sessions", of_user(subject.as_str())), None)
            .map(drop)
    }

    fn end_session(&self, subject: &Subject, session: &str) -> Answered<()> {
        let sessions = format!("{}/sessions", of_user(subject.as_str()));
        self.end(&format!("{sessions}/{}", percent_encode(session)))
    }

    fn passkeys(&self, subject: &Subject) -> Answered<Vec<ObservedPasskey>> {
        let target = format!("{}/webauthn-credentials", of_user(subject.as_str()));
        let passkeys: Vec<Passkey> = read(&self.call("GET", &target, None)?)?;
        passkeys.into_iter().map(Passkey::observed).collect()
    }

    fn remove_passkey(&self, subject: &Subject, passkey: &str) -> Answered<()> {
        let passkeys = format!("{}/webauthn-credentials", of_user(subject.as_str()));
        self.end(&format!("{passkeys}/{}", percent_encode(passkey)))
    }

    fn login_code(&self, subject: &Subject, lifetime: Duration) -> Answered<Secret> {
        let target = format!("{}/one-time-access-token", of_user(subject.as_str()));
        let answer = self.call("POST", &target, Some(&json!({ "ttl": lifetime.as_secs() })))?;
        let code: Code = read(&answer)?;
        Ok(Secret::new(code.token))
    }

    fn void_code(&self, code: &Secret) -> Answered<Voided> {
        let body = json!({ "token": code.expose() });
        let answer = self.way.send(&request(Caller::Nobody, "POST", CODES, Some(&body)))?;
        match answer.status {
            200 => {
                // Nobody but this call has the session: when it cannot be ended now, nobody can use it.
                let session = cookies(&answer);
                let _ended = self
                    .way
                    .call(Caller::Session(&session), "POST", "/api/webauthn/logout", None);
                Ok(Voided::Done)
            }
            401 => Ok(Voided::NotTaken),
            403 => Ok(Voided::Deactivated),
            status => Err(ProviderError::Refused(status)),
        }
    }

    fn scopes(&self, subject: &Subject, client: &str) -> Answered<Option<ObservedScopes>> {
        let (client, person) = (percent_encode(client), percent_encode(subject.as_str()));
        let target = format!("/api/admin/clients/{client}/preview/{person}?scopes=openid");
        match self.call("GET", &target, None) {
            Ok(answer) => Ok(Some(read::<Preview>(&answer)?.scopes())),
            Err(ProviderError::Refused(403)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn groups(&self) -> Answered<Vec<ObservedGroup>> {
        let listed: Vec<Identified> = self.every(GROUPS, "&sort[column]=name", |_| false)?;
        let whole = |group: Identified| -> Answered<ObservedGroup> {
            let answer = self.call("GET", &format!("{GROUPS}/{}", percent_encode(&group.id)), None)?;
            Ok(read::<Group>(&answer)?.observed())
        };
        listed.into_iter().map(whole).collect()
    }

    fn events(&self, kind: EventKind, since: SystemTime) -> Answered<Vec<Event>> {
        let name = match kind {
            EventKind::PasskeyAdded => "PASSKEY_ADDED",
            EventKind::SignedIn => "SIGN_IN",
        };
        // The newest first: what is older than `since` was already read.
        let query = format!("&filters[event]={name}&sort[column]=createdAt&sort[direction]=desc");
        let is_old = |entry: &Entry| super::answers::moment(&entry.created_at).is_ok_and(|instant| instant < since);
        let entries: Vec<Entry> = self.every("/api/admin/audit-logs", &query, |page: &[Entry]| {
            page.last().is_some_and(is_old)
        })?;
        let events = entries.into_iter().map(|entry| entry.event(kind));
        let events: Vec<Event> = events.collect::<Answered<_>>()?;
        Ok(events.into_iter().filter(|event| event.instant >= since).collect())
    }
}

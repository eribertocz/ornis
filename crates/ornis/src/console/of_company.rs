//! The persons of a company on the console (ACS-5): `ornis` changes nothing in their provider, and believes their token until it
//! ends (ACS-4.2).

use super::entering::{Entrance, Party, signed_in};
use crate::identity::{Authorized, CompanyAdministrators};
use ornis_access::{ConfirmedAction, Mapping, ProductRole, Provider, confirms};
use ornis_clock::{Clock, Monotonic};
use ornis_configuration::HttpsAddress;
use ornis_console::{Fresh, Held, Look, NotSignedIn, Person, Refusal, Returned, SignedIn, Unavailable};
use ornis_identity::exchange::{AnyProvider, Request};
use ornis_identity::{
    Attempt, Discovered, Granted, NotRecognized, RelyingParty, Renewal, Send as Way, SignInError, is_allowed, recognize,
};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The persons of the provider of a company, or of its bridge: `ornis` keeps nothing of them but the last sign-in of an
/// administrator (ACS-5.3).
pub struct OfCompany {
    /// The ways to its provider: that of those who sign in, and that of the sessions that are open. Neither waits for the other.
    ways: Ways,
    /// Its address, as the person wrote it.
    pub issuer: String,
    /// The group of each role.
    pub mapping: Mapping,
    /// Whether an administrator still signs in.
    pub administrators: CompanyAdministrators,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The clock of the tokens.
    pub monotonic: Arc<dyn Monotonic + Send + Sync>,
    party: Party,
}

/// Two ways to one provider.
pub type Ways = (Arc<dyn AnyProvider>, Arc<dyn AnyProvider>);

/// How far the clock of a company may be from this one, as for its tokens.
const SKEW: Duration = Duration::from_secs(300);

/// What a session keeps of the tokens of its person. It is behind one lock, because the refresh token of many providers is good for
/// one use, and a page asks for several things at a time.
struct Kept(Mutex<Tokens>);

struct Tokens {
    /// When they end, on the monotonic clock.
    until: Duration,
    renewal: Option<Renewal>,
    roles: Vec<ProductRole>,
}

impl OfCompany {
    /// Those of the provider at `issuer`, where the console at the address `console` is `client`.
    pub fn new(
        (ways, issuer): (Ways, String),
        (client, console): (String, &str),
        (mapping, administrators): (Mapping, CompanyAdministrators),
        (clock, monotonic): (Arc<dyn Clock + Send + Sync>, Arc<dyn Monotonic + Send + Sync>),
    ) -> Self {
        Self {
            ways,
            issuer,
            mapping,
            administrators,
            clock,
            monotonic,
            party: Party::new(client, console),
        }
    }

    /// Ask the provider for tokens.
    fn ask(
        &self,
        way: &dyn AnyProvider,
        ask: impl FnOnce(&mut RelyingParty, Way<'_>) -> Result<Granted, SignInError>,
    ) -> Result<Granted, NotSignedIn> {
        let send = |address: &HttpsAddress, request: &Request| way.exchange(address, &is_allowed, request);
        let discover = || recognize(way, &self.issuer);
        self.party.ask((&discover, self.clock.now()), |party| ask(party, &send))
    }

    fn tokens(&self, granted: &Granted) -> Tokens {
        Tokens {
            until: self.monotonic.elapsed().saturating_add(granted.lasts),
            renewal: granted.renewal.clone(),
            roles: self.mapping.roles(granted.identity.groups.as_deref()),
        }
    }

    /// The tokens that `renewal` gives, when they are of the same `person` (ADM-1.4). Without them its session ends.
    fn renewed(&self, person: &Person, renewal: &Renewal) -> Option<Tokens> {
        let granted = self
            .ask(self.ways.1.as_ref(), |party, send| {
                party.renew(renewal, send, self.clock.now())
            })
            .ok()?;
        let who = &granted.identity.sign_in;
        let is_same = (&who.issuer, &who.subject) == (&person.issuer, &person.subject);
        is_same.then(|| self.tokens(&granted))
    }

    fn discover(&self) -> Result<Discovered, NotRecognized> {
        recognize(self.ways.0.as_ref(), &self.issuer)
    }
}

impl Entrance for OfCompany {
    fn begin(&self, attempt: &Attempt, fresh: Option<&Person>) -> Result<String, Unavailable> {
        let party = self.party.with(&|| self.discover())?;
        Ok(party.address(attempt, fresh.is_some()))
    }

    fn finish(&self, attempt: &Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn> {
        let came = (returned.state, Some(returned.code));
        let granted = self.ask(self.ways.0.as_ref(), |party, send| {
            party.finish(attempt, came, send, self.clock.now())
        })?;
        let tokens = self.tokens(&granted);
        if tokens.roles.contains(&ProductRole::Administrator) {
            // On a full disk the next sign-in writes it.
            let _kept = self.administrators.signed_in(self.clock.now());
        }
        let roles = tokens.roles.clone();
        let held = Held::new(Kept(Mutex::new(tokens)));
        Ok(signed_in(granted.identity, None, roles, Some(held), SKEW))
    }

    fn look(&self, person: &Person, _: Look) -> Result<Option<Person>, Unavailable> {
        let Some(Kept(kept)) = person.held.as_ref().and_then(Held::get) else {
            return Ok(None);
        };
        let mut tokens = kept.lock().unwrap_or_else(PoisonError::into_inner);
        // The token is all that `ornis` knows of the roles, until it ends (ACS-4.2).
        if self.monotonic.elapsed() >= tokens.until {
            let Some(renewed) = tokens.renewal.take().and_then(|renewal| self.renewed(person, &renewal)) else {
                return Ok(None);
            };
            *tokens = renewed;
        }
        Ok(Some(Person {
            roles: tokens.roles.clone(),
            ..person.clone()
        }))
    }

    fn leave(&self, _: &Person) -> Option<String> {
        let party = self.party.with(&|| self.discover()).ok()?;
        let address = party.provider.sign_out?;
        let separator = if address.contains('?') { '&' } else { '?' };
        // The token of the person would tell the provider which session, but no token is ever in an address (ENG-1.15).
        let console = self.party.returns.strip_suffix("signed-in").unwrap_or_default();
        let fields = [
            ("client_id", self.party.client.as_str()),
            ("post_logout_redirect_uri", console),
        ];
        Some(format!(
            "{address}{separator}{}",
            ornis_identity::encoding::form(&fields)
        ))
    }

    fn name_of(&self, _: &str, _: &str) -> Option<String> {
        None
    }

    fn count(&self) -> Option<(usize, usize)> {
        None
    }

    fn authorize(&self, action: ConfirmedAction, person: &Person, fresh: &Fresh) -> Result<Authorized, Refusal> {
        let identity = (person.issuer.as_str(), person.subject.as_str());
        let confirmed = confirms(
            Provider::Company,
            &fresh.sign_in,
            identity,
            fresh.asked,
            self.clock.now(),
            false,
        );
        confirmed.map_err(|_| Refusal::unconfirmed())?;
        Ok(Authorized::of_company(action, identity))
    }
}

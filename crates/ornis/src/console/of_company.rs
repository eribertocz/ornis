//! The persons of a company on the console (ACS-5): `ornis` changes nothing in their provider, and believes their token until it
//! ends (ACS-4.2).

use super::entering::{Entrance, Party, signed_in};
use crate::identity::{Authorized, CompanyAdministrators};
use ornis_access::{ConfirmedAction, Mapping, ProductRole, Provider, confirms};
use ornis_clock::{Clock, Monotonic};
use ornis_configuration::HttpsAddress;
use ornis_console::{Fresh, Look, NotSignedIn, Person, Refusal, Returned, SignedIn, Unavailable};
use ornis_identity::exchange::{Answer, AnyProvider, NoAnswer, Request};
use ornis_identity::{Attempt, Discovered, NotRecognized, is_allowed, recognize};
use serde::Deserialize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The persons of the provider of a company, or of its bridge: `ornis` keeps nothing of them but the last sign-in of an
/// administrator (ACS-5.3).
pub struct OfCompany {
    /// The way to its provider.
    pub way: Arc<dyn AnyProvider>,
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

/// What a provider says of an access token besides it.
#[derive(Deserialize)]
struct Lifetime {
    expires_in: Option<u64>,
}

/// How long a session of the console trusts a token whose provider does not say how long it lives.
const UNSAID: Duration = Duration::from_secs(300);

impl OfCompany {
    /// Those of the provider at `issuer`, where the console at the address `console` is `client`.
    pub fn new(
        (way, issuer): (Arc<dyn AnyProvider>, String),
        (client, console): (String, &str),
        (mapping, administrators): (Mapping, CompanyAdministrators),
        (clock, monotonic): (Arc<dyn Clock + Send + Sync>, Arc<dyn Monotonic + Send + Sync>),
    ) -> Self {
        Self {
            way,
            issuer,
            mapping,
            administrators,
            clock,
            monotonic,
            party: Party::new(client, console),
        }
    }

    fn discover(&self) -> Result<Discovered, NotRecognized> {
        recognize(self.way.as_ref(), &self.issuer)
    }
}

impl Entrance for OfCompany {
    fn begin(&self, attempt: &Attempt, fresh: Option<&Person>) -> Result<String, Unavailable> {
        let party = self.party.with(&|| self.discover())?;
        Ok(party.address(attempt, fresh.is_some()))
    }

    fn finish(&self, attempt: &Attempt, returned: &Returned<'_>) -> Result<SignedIn, NotSignedIn> {
        let lives = Mutex::new(UNSAID);
        let send = |address: &HttpsAddress, request: &Request| -> Result<Answer, NoAnswer> {
            let answer = self.way.exchange(address, &is_allowed, request)?;
            if let Ok(Lifetime {
                expires_in: Some(seconds),
            }) = serde_json::from_slice(&answer.body)
            {
                *lives.lock().unwrap_or_else(PoisonError::into_inner) = Duration::from_secs(seconds);
            }
            Ok(answer)
        };
        let discover = || self.discover();
        let identity = self
            .party
            .finish(&discover, (attempt, returned), &send, self.clock.as_ref())?;
        let roles = self.mapping.roles(identity.groups.as_deref());
        if roles.contains(&ProductRole::Administrator) {
            // On a full disk the next sign-in writes it.
            let _kept = self.administrators.signed_in(self.clock.now());
        }
        let lives = *lives.lock().unwrap_or_else(PoisonError::into_inner);
        let until = self.monotonic.elapsed().saturating_add(lives);
        Ok(signed_in(identity, None, roles, Some(until)))
    }

    fn look(&self, person: &Person, _: Look) -> Result<Option<Person>, Unavailable> {
        // Its token is all that `ornis` knows of its roles, until it ends (ACS-4.2).
        let is_known = person.until.is_some_and(|until| self.monotonic.elapsed() < until);
        Ok(is_known.then(|| person.clone()))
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

    fn count(&self) -> (usize, usize) {
        (0, 0)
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

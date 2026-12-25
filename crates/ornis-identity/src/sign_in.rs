//! `ornis` as the relying party of the console (IDP-7.1, ADM-1.3): the authorization code flow with PKCE, and
//! the fresh sign-in that confirms an action (ACS-3.5).

use crate::discovery::{Discovered, path_of};
use crate::encoding::{code_challenge, form};
use crate::exchange::{Answer, NoAnswer, Request};
use crate::keys::{Expected, Identity, TokenRefused};
use crate::secret::Secret;
use ornis_configuration::HttpsAddress;
use ornis_random::{Randomness, RandomnessError};
use serde::Deserialize;
use std::fmt;
use std::time::SystemTime;

/// Sends a request to the host of an address, with the limits of the provider in use.
pub type Send<'a> = &'a dyn Fn(&HttpsAddress, &Request) -> Result<Answer, NoAnswer>;

/// One sign-in that began: what ties its return to the browser that began it (ADM-1.4).
#[derive(Clone, Debug)]
pub struct Attempt {
    /// Returned with the code.
    pub state: Secret,
    /// Returned inside the ID token.
    pub nonce: Secret,
    verifier: Secret,
}

impl Attempt {
    /// A new one.
    pub fn draw(randomness: &dyn Randomness) -> Result<Self, RandomnessError> {
        Ok(Self {
            state: Secret::draw(randomness)?,
            nonce: Secret::draw(randomness)?,
            verifier: Secret::draw(randomness)?,
        })
    }
}

/// Why a sign-in gives no identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInError {
    /// It came back with the state of another one: nothing was asked.
    OtherState,
    /// The provider or the person refused it.
    Refused,
    /// The provider did not answer.
    Unreachable,
    /// The token is not one for it.
    Token(TokenRefused),
}

impl fmt::Display for SignInError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OtherState => formatter.write_str("the return is of another sign-in"),
            Self::Refused => formatter.write_str("the sign-in was refused"),
            Self::Unreachable => formatter.write_str("the provider does not answer"),
            Self::Token(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for SignInError {}

/// A client of `ornis` in a provider.
#[derive(Clone, Debug)]
pub struct RelyingParty {
    /// The provider.
    pub provider: Discovered,
    /// The client.
    pub client: String,
    /// Its secret, when the provider gave it one.
    pub secret: Option<Secret>,
    /// Where the person comes back.
    pub returns: String,
    /// The claim that carries the groups.
    pub groups_claim: String,
}

#[derive(Deserialize)]
struct Tokens {
    id_token: String,
}

impl RelyingParty {
    /// Where the browser goes for `attempt`. `is_fresh` asks the person to sign in now, whatever session it
    /// has (ACS-3.5).
    pub fn address(&self, attempt: &Attempt, is_fresh: bool) -> String {
        let challenge = code_challenge(attempt.verifier.expose());
        let mut fields = vec![
            ("response_type", "code"),
            ("client_id", self.client.as_str()),
            ("redirect_uri", self.returns.as_str()),
            ("scope", "openid profile email"),
            ("state", attempt.state.expose()),
            ("nonce", attempt.nonce.expose()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
        ];
        if is_fresh {
            fields.push(("max_age", "0"));
        }
        let begins = &self.provider.authorization;
        let separator = if begins.contains('?') { '&' } else { '?' };
        format!("{begins}{separator}{}", form(&fields))
    }

    /// Who signed in, when `attempt` came back with `state` and `code`. The keys are read again when none of
    /// those that are known signed the token, because a provider changes them.
    pub fn finish(
        &mut self,
        attempt: &Attempt,
        (state, code): (&str, &str),
        send: Send<'_>,
        now: SystemTime,
    ) -> Result<Identity, SignInError> {
        if state != attempt.state.expose() {
            return Err(SignInError::OtherState);
        }
        let mut fields = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", self.returns.as_str()),
            ("client_id", self.client.as_str()),
            ("code_verifier", attempt.verifier.expose()),
        ];
        fields.extend(self.secret.iter().map(|secret| ("client_secret", secret.expose())));
        let answer = send(&self.provider.token, &posted(&self.provider.token, &fields));
        let answer = answer.map_err(|_| SignInError::Unreachable)?;
        if answer.status != 200 {
            return Err(SignInError::Refused);
        }
        let tokens: Tokens = serde_json::from_slice(&answer.body).map_err(|_| SignInError::Refused)?;
        match self.verify(&tokens.id_token, attempt, now) {
            Err(TokenRefused::UnknownKey) => {
                self.read_keys(send)?;
                self.verify(&tokens.id_token, attempt, now).map_err(SignInError::Token)
            }
            verified => verified.map_err(SignInError::Token),
        }
    }

    fn verify(&self, token: &str, attempt: &Attempt, now: SystemTime) -> Result<Identity, TokenRefused> {
        let expected = Expected {
            issuer: &self.provider.issuer,
            client: &self.client,
            nonce: attempt.nonce.expose(),
            groups_claim: &self.groups_claim,
            now,
        };
        self.provider.keys.verify(token, expected)
    }

    fn read_keys(&mut self, send: Send<'_>) -> Result<(), SignInError> {
        let request = Request {
            method: "GET".to_owned(),
            target: path_of(&self.provider.keys_at),
            ..Request::default()
        };
        let answer = send(&self.provider.keys_at, &request).map_err(|_| SignInError::Unreachable)?;
        let keys = (answer.status == 200)
            .then(|| crate::keys::Keys::read(&answer.body))
            .flatten();
        self.provider.keys = keys.ok_or(SignInError::Unreachable)?;
        Ok(())
    }
}

/// The request that posts `fields` to `address` as a form.
pub(crate) fn posted(address: &HttpsAddress, fields: &[(&str, &str)]) -> Request {
    let mut request = Request {
        method: "POST".to_owned(),
        target: path_of(address),
        ..Request::default()
    }
    .header("content-type", "application/x-www-form-urlencoded")
    .header("accept", "application/json");
    request.body = form(fields).into_bytes();
    request
}

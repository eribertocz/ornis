//! `ornis` as the relying party of the console (IDP-7.1, ADM-1.3): the authorization code flow with PKCE, and
//! the fresh sign-in that confirms an action (ACS-3.5).

use crate::discovery::{Discovered, path_of};
use crate::encoding::{code_challenge, form};
use crate::exchange::{Answer, NoAnswer, Request};
use crate::keys::{Expected, Identity, Keys, TokenRefused};
use crate::secret::Secret;
use ornis_configuration::HttpsAddress;
use ornis_random::{Randomness, RandomnessError};
use serde::Deserialize;
use std::fmt;
use std::time::{Duration, SystemTime};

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
    expires_in: Option<u64>,
    refresh_token: Option<String>,
}

/// What a sign-in gave, or its renewal.
#[derive(Clone, Debug)]
pub struct Granted {
    /// Who signed in.
    pub identity: Identity,
    /// How long it lasts: as the access token, or as the ID token when the provider does not say it (ACS-4.2).
    pub lasts: Duration,
    /// What renews it, when the provider gave something.
    pub renewal: Option<Renewal>,
}

/// What renews a sign-in: it is only in the memory.
#[derive(Clone, Debug)]
pub struct Renewal {
    refresh: Secret,
    nonce: Secret,
}

/// Looks at a token with the keys of a provider.
type Verify = fn(&Keys, &str, Expected<'_>) -> Result<Identity, TokenRefused>;

/// What `tokens` give, whose person is `identity`. A provider that gives no new refresh token lets the one of `before` be used again.
fn granted(tokens: Tokens, identity: Identity, before: Option<&Secret>, nonce: &Secret, now: SystemTime) -> Granted {
    let refresh = tokens.refresh_token.map(Secret::new).or_else(|| before.cloned());
    let left = || identity.ends.duration_since(now).unwrap_or_default();
    Granted {
        lasts: tokens.expires_in.map_or_else(left, Duration::from_secs),
        renewal: refresh.map(|refresh| Renewal {
            refresh,
            nonce: nonce.clone(),
        }),
        identity,
    }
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

    /// Who signed in, when `attempt` came back with `state` and `code`; without a code the person or the provider refused it.
    pub fn finish(
        &mut self,
        attempt: &Attempt,
        (state, code): (&str, Option<&str>),
        send: Send<'_>,
        now: SystemTime,
    ) -> Result<Granted, SignInError> {
        if state != attempt.state.expose() {
            return Err(SignInError::OtherState);
        }
        let code = code.ok_or(SignInError::Refused)?;
        let mut fields = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", self.returns.as_str()),
            ("client_id", self.client.as_str()),
            ("code_verifier", attempt.verifier.expose()),
        ];
        let tokens = self.ask(&mut fields, send)?;
        let expected = (Keys::verify as Verify, attempt.nonce.expose());
        let identity = self.identity(&tokens.id_token, expected, send, now)?;
        Ok(granted(tokens, identity, None, &attempt.nonce, now))
    }

    /// The same person as the provider knows it now, with `renewal`. Whoever asks compares who it is.
    pub fn renew(&mut self, renewal: &Renewal, send: Send<'_>, now: SystemTime) -> Result<Granted, SignInError> {
        let mut fields = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", renewal.refresh.expose()),
            ("client_id", self.client.as_str()),
        ];
        let tokens = self.ask(&mut fields, send)?;
        let expected = (Keys::verify_renewed as Verify, renewal.nonce.expose());
        let identity = self.identity(&tokens.id_token, expected, send, now)?;
        Ok(granted(tokens, identity, Some(&renewal.refresh), &renewal.nonce, now))
    }

    /// Ask the provider for tokens with `fields`.
    fn ask<'a>(&'a self, fields: &mut Vec<(&'a str, &'a str)>, send: Send<'_>) -> Result<Tokens, SignInError> {
        fields.extend(self.secret.iter().map(|secret| ("client_secret", secret.expose())));
        let answer = send(&self.provider.token, &posted(&self.provider.token, fields));
        let answer = answer.map_err(|_| SignInError::Unreachable)?;
        if answer.status != 200 {
            return Err(SignInError::Refused);
        }
        serde_json::from_slice(&answer.body).map_err(|_| SignInError::Refused)
    }

    /// Who `token` is of. The keys are read again when none of those that are known signed it, because a provider changes them.
    fn identity(
        &mut self,
        token: &str,
        (verify, nonce): (Verify, &str),
        send: Send<'_>,
        now: SystemTime,
    ) -> Result<Identity, SignInError> {
        let verified = |party: &Self| {
            let expected = Expected {
                issuer: &party.provider.issuer,
                client: &party.client,
                nonce,
                groups_claim: &party.groups_claim,
                now,
            };
            verify(&party.provider.keys, token, expected)
        };
        let first = verified(self);
        if first == Err(TokenRefused::UnknownKey) {
            self.read_keys(send)?;
            return verified(self).map_err(SignInError::Token);
        }
        first.map_err(SignInError::Token)
    }

    fn read_keys(&mut self, send: Send<'_>) -> Result<(), SignInError> {
        let request = Request {
            method: "GET".to_owned(),
            target: path_of(&self.provider.keys_at),
            ..Request::default()
        };
        let answer = send(&self.provider.keys_at, &request).map_err(|_| SignInError::Unreachable)?;
        let keys = (answer.status == 200).then(|| Keys::read(&answer.body)).flatten();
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

//! An invented provider of OpenID Connect: it signs in whoever a test says, and gives a token only for its own code, its client
//! and the proof of who began (PKCE).
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use ornis_clock::Clock;
use ornis_configuration::HttpsAddress;
use ornis_identity::encoding::{base64url, code_challenge, percent_encode, query_value};
use ornis_identity::exchange::{Answer, AnyProvider, LocalProvider, NoAnswer, Request};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

/// Somebody who signed in and whose code nobody used yet.
struct Waiting {
    claims: Value,
    challenge: String,
}

/// What a test decides and reads.
#[derive(Default)]
pub struct Known {
    waiting: BTreeMap<String, Waiting>,
    /// What each refresh token renews: each is good for one use.
    refreshes: BTreeMap<String, Value>,
    /// Whether it gives refresh tokens.
    pub gives_refresh: bool,
    /// How many times somebody renewed, or tried it.
    pub renewed: usize,
    made: usize,
    /// How many times its document was asked for.
    pub read: usize,
    /// Members that every token has besides the usual ones, or in their place.
    pub claims: BTreeMap<String, Value>,
    /// Whether it does not answer.
    pub is_away: bool,
    /// Whether the address of its tokens is another one.
    pub is_moved: bool,
    /// The seconds that an access token lives.
    pub lives: Option<u64>,
    /// The addresses to which a browser went.
    pub visits: Vec<String>,
}

/// The provider. Its copies are the same.
#[derive(Clone)]
pub struct Provider {
    issuer: String,
    client: String,
    clock: Arc<dyn Clock + Send + Sync>,
    key: Arc<Mutex<EcdsaKeyPair>>,
    known: Arc<Mutex<Known>>,
}

impl Provider {
    pub fn new(issuer: &str, client: &str, clock: Arc<dyn Clock + Send + Sync>) -> Self {
        let key = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).expect("a key");
        Self {
            issuer: issuer.to_owned(),
            client: client.to_owned(),
            clock,
            key: Arc::new(Mutex::new(key)),
            known: Arc::default(),
        }
    }

    /// From now on it signs with another key, that has the name of the one before.
    pub fn changes_its_key(&self) {
        let key = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).expect("a key");
        *self.key.lock().expect("no panic") = key;
    }

    pub fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The browser is at `address`, where `subject` signs in: the address to which it goes back.
    pub fn sign_in(&self, address: &str, subject: &str) -> String {
        let query = address.split_once('?').expect("a query").1;
        let value = |name: &str| query_value(query, name).expect(name);
        assert_eq!(
            (value("client_id"), value("response_type")),
            (self.client.clone(), "code".to_owned())
        );
        assert_eq!(value("code_challenge_method"), "S256");
        let now = self
            .clock
            .now()
            .duration_since(UNIX_EPOCH)
            .expect("after 1970")
            .as_secs();
        let mut known = self.known();
        known.visits.push(address.to_owned());
        known.made += 1;
        let (code, session) = (format!("code-{}", known.made), format!("session-{}", known.made));
        let mut claims = json!({
            "iss": self.issuer, "sub": subject, "aud": self.client, "iat": now, "exp": now + 300, "auth_time": now,
            "amr": ["phr"], "sid": session, "nonce": value("nonce"), "name": format!("{subject} at the provider"),
        });
        for (name, value) in &known.claims {
            claims[name] = value.clone();
        }
        let challenge = value("code_challenge");
        known.waiting.insert(code.clone(), Waiting { claims, challenge });
        format!(
            "{}?code={code}&state={}",
            value("redirect_uri"),
            percent_encode(&value("state"))
        )
    }

    fn token(&self, claims: &Value) -> String {
        let head = json!({ "alg": "ES256", "typ": "JWT", "kid": "one" });
        let part = |value: &Value| base64url(value.to_string().as_bytes());
        let text = format!("{}.{}", part(&head), part(claims));
        let key = self.key.lock().expect("no panic");
        let signature = key.sign(&SystemRandom::new(), text.as_bytes()).expect("signed");
        format!("{text}.{}", base64url(signature.as_ref()))
    }

    fn exchanged(&self, form: &str) -> (u16, Value) {
        let value = |name: &str| query_value(form, name).unwrap_or_default();
        let mut known = self.known();
        if value("grant_type") == "refresh_token" {
            known.renewed += 1;
            let claims = known.refreshes.remove(&value("refresh_token"));
            let refused = || (400, json!({ "error": "invalid_grant" }));
            return claims.map_or_else(refused, |claims| self.gives(&mut known, claims));
        }
        let waiting = known.waiting.remove(&value("code"));
        let is_right = |waiting: &Waiting| code_challenge(&value("code_verifier")) == waiting.challenge;
        let Some(waiting) = waiting.filter(is_right).filter(|_| value("client_id") == self.client) else {
            return (400, json!({ "error": "invalid_grant" }));
        };
        self.gives(&mut known, waiting.claims)
    }

    /// The tokens of the person of `claims`, whose groups and subject may be others by now.
    fn gives(&self, known: &mut Known, mut claims: Value) -> (u16, Value) {
        for (name, value) in &known.claims {
            claims[name] = value.clone();
        }
        let now = self.seconds();
        (claims["iat"], claims["exp"]) = (json!(now), json!(now + 300));
        let mut answer = json!({ "access_token": "opaque", "token_type": "Bearer", "id_token": self.token(&claims) });
        if let Some(lives) = known.lives {
            answer["expires_in"] = json!(lives);
        }
        if known.gives_refresh {
            known.made += 1;
            let refresh = format!("refresh-{}", known.made);
            answer["refresh_token"] = json!(refresh);
            known.refreshes.insert(refresh, claims);
        }
        (200, answer)
    }

    fn seconds(&self) -> u64 {
        self.clock
            .now()
            .duration_since(UNIX_EPOCH)
            .expect("after 1970")
            .as_secs()
    }

    fn answer(&self, target: &str, body: &[u8]) -> Result<Answer, NoAnswer> {
        if self.known().is_away {
            return Err(NoAnswer::Silent);
        }
        self.known().read += usize::from(target.starts_with("/.well-known"));
        let (issuer, is_moved) = (&self.issuer, self.known().is_moved);
        let tokens = if is_moved { "/tokens" } else { "/token" };
        let (status, body) = match target {
            "/.well-known/openid-configuration" => (
                200,
                json!({
                    "issuer": issuer, "authorization_endpoint": format!("{issuer}/authorize"),
                    "token_endpoint": format!("{issuer}{tokens}"), "jwks_uri": format!("{issuer}/keys"),
                    "end_session_endpoint": format!("{issuer}/end"), "response_types_supported": ["code"],
                    "subject_types_supported": ["public"], "id_token_signing_alg_values_supported": ["ES256"],
                }),
            ),
            "/keys" => {
                let own = self.key.lock().expect("no panic");
                let point = own.public_key().as_ref();
                let key = json!({
                    "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": "one",
                    "x": base64url(&point[1..33]), "y": base64url(&point[33..65]),
                });
                (200, json!({ "keys": [key] }))
            }
            target if target == tokens => self.exchanged(std::str::from_utf8(body).expect("a form")),
            _ => (404, Value::Null),
        };
        Ok(Answer {
            status,
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        })
    }

    /// How long a session that it signs in may live, for tests that let the time pass.
    pub fn lives(&self, lives: Duration) {
        self.known().lives = Some(lives.as_secs());
    }
}

impl LocalProvider for Provider {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        self.answer(&request.target, &request.body)
    }
}

impl AnyProvider for Provider {
    fn exchange(
        &self,
        address: &HttpsAddress,
        _: &(dyn Fn(IpAddr) -> bool + Sync),
        request: &Request,
    ) -> Result<Answer, NoAnswer> {
        assert!(address.as_str().starts_with(&self.issuer), "{}", address.as_str());
        self.answer(&request.target, &request.body)
    }
}

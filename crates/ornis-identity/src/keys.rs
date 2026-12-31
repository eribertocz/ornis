//! The published keys of a provider, and the ID tokens that they sign.

use crate::encoding::base64url;
use aws_lc_rs::digest::{SHA256, digest};
use jsonwebtoken::jwk::{AlgorithmParameters, EllipticCurve, Jwk, PublicKeyUse};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use ornis_access::FreshSignIn;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::fmt;
use std::time::{Duration, SystemTime};

/// How far the clock of a provider may be from this one.
const SKEW: Duration = Duration::from_secs(300);
/// The most keys that are looked at.
const MOST_KEYS: usize = 100;

/// The keys of a provider that can sign an ID token. Those of another use or kind are left out.
#[derive(Clone)]
pub struct Keys(Vec<Jwk>);

impl fmt::Debug for Keys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Keys({})", self.0.len())
    }
}

/// Why an ID token is not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenRefused {
    /// None of the keys signed it: they may have changed since they were read.
    UnknownKey,
    /// Its signature, its issuer, its client, its nonce or its times are wrong, or it is not one.
    Wrong,
}

impl fmt::Display for TokenRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UnknownKey => "no known key signed the token",
            Self::Wrong => "the token is not one for this sign-in",
        })
    }
}

impl std::error::Error for TokenRefused {}

/// What an ID token has to say.
#[derive(Clone, Copy, Debug)]
pub struct Expected<'a> {
    /// The issuer.
    pub issuer: &'a str,
    /// The client.
    pub client: &'a str,
    /// The nonce of the sign-in that it ends.
    pub nonce: &'a str,
    /// The claim that carries the groups.
    pub groups_claim: &'a str,
    /// The time now.
    pub now: SystemTime,
}

/// Who signed in, as an ID token that was verified says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// Who, when and how: what a confirmation looks at (ACS-3.5).
    pub sign_in: FreshSignIn,
    /// When the token was given, by the clock of its provider.
    pub issued: SystemTime,
    /// When the token ends.
    pub ends: SystemTime,
    /// The session of the provider, when the token names it.
    pub session: Option<String>,
    /// The groups; `None` when the token has no such claim (ACS-2.3).
    pub groups: Option<Vec<String>>,
    /// The name, only to be shown.
    pub name: Option<String>,
    /// The mail address, only to be shown.
    pub mail: Option<String>,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    aud: Audience,
    exp: u64,
    iat: u64,
    nonce: Option<String>,
    azp: Option<String>,
    auth_time: Option<u64>,
    amr: Option<Vec<String>>,
    sid: Option<String>,
    name: Option<String>,
    email: Option<String>,
    #[serde(flatten)]
    others: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Several(Vec<String>),
}

impl Audience {
    /// Whether it is only `client`, or names it among others.
    fn holds(&self, client: &str) -> bool {
        match self {
            Self::One(one) => one == client,
            Self::Several(several) => several.iter().any(|one| one == client),
        }
    }

    const fn is_several(&self) -> bool {
        matches!(self, Self::Several(several) if several.len() > 1)
    }
}

/// The algorithms whose public keys a provider publishes, and that `key` may use. A symmetric one never is.
fn algorithms(key: &Jwk) -> &'static [Algorithm] {
    use Algorithm::{ES256, ES384, EdDSA, PS256, PS384, PS512, RS256, RS384, RS512};
    match &key.algorithm {
        AlgorithmParameters::RSA(_) => &[RS256, RS384, RS512, PS256, PS384, PS512],
        AlgorithmParameters::EllipticCurve(curve) => match curve.curve {
            EllipticCurve::P256 => &[ES256],
            EllipticCurve::P384 => &[ES384],
            _ => &[],
        },
        AlgorithmParameters::OctetKeyPair(pair) if pair.curve == EllipticCurve::Ed25519 => &[EdDSA],
        _ => &[],
    }
}

/// The keys of a JSON Web Key Set, whatever each of them is.
#[derive(Deserialize)]
struct Set {
    keys: Vec<Value>,
}

/// The SHA-256 of the JSON Web Key Set `bytes`, the same in whatever order its keys and their members come, in base64url; `None`
/// when it is not one, or has no key.
pub fn digest_of_keys(bytes: &[u8]) -> Option<String> {
    let set: Set = serde_json::from_slice(bytes).ok()?;
    let mut keys: Vec<String> = set.keys.iter().map(Value::to_string).collect();
    keys.sort_unstable();
    let digest = digest(&SHA256, keys.join("\n").as_bytes());
    (!keys.is_empty()).then(|| base64url(digest.as_ref()))
}

impl Keys {
    /// The keys of the JSON Web Key Set `bytes`, or `None` when none of them can sign an ID token.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let set: Set = serde_json::from_slice(bytes).ok()?;
        let known = set.keys.into_iter().take(MOST_KEYS);
        let known = known.filter_map(|key| serde_json::from_value::<Jwk>(key).ok());
        let signs = |key: &Jwk| !matches!(key.common.public_key_use, Some(PublicKeyUse::Encryption));
        let keys: Vec<Jwk> = known.filter(|key| signs(key) && !algorithms(key).is_empty()).collect();
        (!keys.is_empty()).then_some(Self(keys))
    }

    /// The person of `token`, which a renewal gave (OpenID Connect Core, 12.2): it may say no nonce, and one that it says is that of
    /// the sign-in.
    pub fn verify_renewed(&self, token: &str, expected: Expected<'_>) -> Result<Identity, TokenRefused> {
        let claims = self.claims_of(token)?;
        let nonce = claims.nonce.clone().unwrap_or_else(|| expected.nonce.to_owned());
        identity(
            Claims {
                nonce: Some(nonce),
                ..claims
            },
            expected,
        )
    }

    /// Who signed in with `token`, when one of these keys signed it and it says what is `expected`.
    pub fn verify(&self, token: &str, expected: Expected<'_>) -> Result<Identity, TokenRefused> {
        identity(self.claims_of(token)?, expected)
    }

    /// What `token` says, when one of these keys signed it.
    fn claims_of(&self, token: &str) -> Result<Claims, TokenRefused> {
        let header = decode_header(token).map_err(|_| TokenRefused::Wrong)?;
        let is_named = |key: &&Jwk| match (&header.kid, &key.common.key_id) {
            (Some(token), Some(key)) => token == key,
            // Without a name on both sides, only a single key says which one it is.
            _ => self.0.len() == 1,
        };
        let is_for = |key: &&Jwk| match key.common.key_algorithm {
            Some(own) => own.to_string() == format!("{:?}", header.alg),
            None => true,
        };
        let mut keys = self.0.iter().filter(is_named).filter(is_for);
        let key = keys.find(|key| algorithms(key).contains(&header.alg));
        let key = key.ok_or(TokenRefused::UnknownKey)?;
        let public = DecodingKey::from_jwk(key).map_err(|_| TokenRefused::Wrong)?;
        let mut validation = Validation::new(header.alg);
        // Every claim is looked at below, with the clock of `ornis` (ENG-1.7).
        (validation.validate_exp, validation.validate_aud) = (false, false);
        validation.required_spec_claims.clear();
        let decoded = decode::<Claims>(token, &public, &validation);
        decoded.map(|decoded| decoded.claims).map_err(|_| TokenRefused::Wrong)
    }
}

/// The identity that `claims` say, when they are what is `expected` (OpenID Connect Core, 3.1.3.7).
fn identity(claims: Claims, expected: Expected<'_>) -> Result<Identity, TokenRefused> {
    let instant = |seconds: u64| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds));
    let (ends, issued) = instant(claims.exp)
        .zip(instant(claims.iat))
        .ok_or(TokenRefused::Wrong)?;
    // Nothing is added to an instant that the provider wrote: there may be none after it.
    let is_near = |one: SystemTime, later: SystemTime| later.duration_since(one).is_ok_and(|apart| apart < SKEW);
    let is_now = expected.now < ends || is_near(ends, expected.now);
    let is_now = is_now && (issued <= expected.now || is_near(expected.now, issued));
    let is_party = claims
        .azp
        .as_deref()
        .map_or(!claims.aud.is_several(), |party| party == expected.client);
    let is_right = claims.iss == expected.issuer
        && claims.aud.holds(expected.client)
        && claims.nonce.as_deref() == Some(expected.nonce)
        && !claims.sub.is_empty();
    if !(is_now && is_party && is_right) {
        return Err(TokenRefused::Wrong);
    }
    let auth_time = claims
        .auth_time
        .map(|seconds| instant(seconds).ok_or(TokenRefused::Wrong));
    let texts = |value: &Value| match value {
        Value::String(one) => Some(vec![one.clone()]),
        Value::Array(several) => several.iter().map(|one| one.as_str().map(str::to_owned)).collect(),
        _ => None,
    };
    Ok(Identity {
        sign_in: FreshSignIn {
            issuer: claims.iss,
            subject: claims.sub,
            instant: auth_time.transpose()?,
            methods: claims.amr,
        },
        issued,
        ends,
        session: claims.sid,
        groups: claims.others.get(expected.groups_claim).and_then(texts),
        name: claims.name,
        mail: claims.email,
    })
}

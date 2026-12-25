//! An invented provider of a company, its keys and the network that leads to it.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program"
)]

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use ornis_configuration::HttpsAddress;
use ornis_identity::encoding::base64url;
use ornis_identity::exchange::{Answer, AnyProvider, NoAnswer, Request};
use ornis_identity::{RelyingParty, Secret, recognize};
use serde_json::{Value, json};
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};
pub const ISSUER: &str = "https://login.example.com/company";
pub const CLIENT: &str = "ceyx-at-the-company";
pub const RETURNS: &str = "https://office.example/signin/return";

pub fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

pub struct Signer(EcdsaKeyPair);

impl Signer {
    pub fn new() -> Self {
        let made = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).expect("a key");
        Self(made)
    }

    pub fn key(&self, name: &str) -> Value {
        let point = self.0.public_key().as_ref();
        json!({
            "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": name,
            "x": base64url(&point[1..33]), "y": base64url(&point[33..65]),
        })
    }

    pub fn token(&self, name: &str, claims: &Value) -> String {
        let head = json!({ "alg": "ES256", "typ": "JWT", "kid": name });
        let text = format!(
            "{}.{}",
            base64url(head.to_string().as_bytes()),
            base64url(claims.to_string().as_bytes())
        );
        let signature = self.0.sign(&SystemRandom::new(), text.as_bytes()).expect("signed");
        format!("{text}.{}", base64url(signature.as_ref()))
    }
}

pub fn document() -> Value {
    json!({
        "issuer": ISSUER,
        "authorization_endpoint": "https://login.example.com/company/authorize?tenant=7",
        "token_endpoint": "https://login.example.com/company/token",
        "jwks_uri": "https://keys.example.com/company.json",
        "response_types_supported": ["code", "id_token"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["ES256"],
        "claims_supported": ["sub"],
    })
}

pub type Script = dyn Fn(&HttpsAddress, &Request) -> Result<Answer, NoAnswer> + Sync;

/// A network of invented providers: every host has the addresses that a test gives.
pub struct Network<'a> {
    script: &'a Script,
    pub addresses: Vec<(&'static str, &'static str)>,
    asked: Mutex<Vec<String>>,
}

impl<'a> Network<'a> {
    pub fn new(script: &'a Script) -> Self {
        Self {
            script,
            addresses: Vec::new(),
            asked: Mutex::default(),
        }
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl AnyProvider for Network<'_> {
    fn exchange(
        &self,
        address: &HttpsAddress,
        condition: &(dyn Fn(IpAddr) -> bool + Sync),
        request: &Request,
    ) -> Result<Answer, NoAnswer> {
        let host = address.host.to_string();
        let known = self.addresses.iter().find(|(name, _)| *name == host);
        let resolved = known.map_or("203.0.113.9", |(_, address)| *address);
        let resolved = host
            .trim_matches(['[', ']'])
            .parse()
            .unwrap_or_else(|_| resolved.parse().expect("an address"));
        if !condition(resolved) {
            return Err(NoAnswer::AddressRefused);
        }
        let headers = request
            .headers
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(",");
        let line = format!("{} {host}{} [{headers}]", request.method, request.target);
        self.asked.lock().unwrap_or_else(PoisonError::into_inner).push(line);
        (self.script)(address, request)
    }
}

pub fn said(status: u16, body: &Value) -> Result<Answer, NoAnswer> {
    Ok(Answer {
        status,
        headers: Vec::new(),
        body: body.to_string().into_bytes(),
    })
}

/// A right provider, whose document is `document`.
pub fn provider(document: Value) -> impl Fn(&HttpsAddress, &Request) -> Result<Answer, NoAnswer> + Sync {
    let keys = json!({ "keys": [Signer::new().key("one")] });
    move |address, _| {
        said(
            200,
            if address.host.to_string() == "keys.example.com" {
                &keys
            } else {
                &document
            },
        )
    }
}

/// The console as a client of that provider, whose keys are those of `signer`.
pub fn party(signer: &Signer) -> RelyingParty {
    let document = json!({ "keys": [signer.key("one")] });
    let script = move |address: &HttpsAddress, _: &Request| {
        said(
            200,
            &if address.host.to_string() == "keys.example.com" {
                document.clone()
            } else {
                crate::company::document()
            },
        )
    };
    RelyingParty {
        provider: recognize(&Network::new(&script), ISSUER).expect("recognized"),
        client: CLIENT.to_owned(),
        secret: Some(Secret::new("the-secret-of-the-client")),
        returns: RETURNS.to_owned(),
        groups_claim: "groups".to_owned(),
    }
}

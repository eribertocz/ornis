//! The tokens of a provider and the sign-in of the console (IDP-2.2, IDP-7.1): what a person who writes one by
//! itself tries.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/company.rs"]
mod company;

use company::*;
use ornis_access::{Provider, confirms};
use ornis_configuration::HttpsAddress;
use ornis_identity::encoding::{base64url, code_challenge, query_value};
use ornis_identity::exchange::{Answer, NoAnswer, Request};
use ornis_identity::{Attempt, Identity, Keys, SignInError, TokenRefused, digest_of_keys};
use ornis_random::CountingRandomness;
use serde_json::{Value, json};

fn claims(change: impl FnOnce(&mut Value)) -> Value {
    let mut claims = json!({
        "iss": ISSUER, "sub": "person-7", "aud": CLIENT, "nonce": "n", "iat": 1_799_999_990_u64,
        "exp": 1_800_000_300_u64, "auth_time": 1_799_999_980_u64, "amr": ["pwd", "mfa"], "sid": "s-1",
        "groups": ["staff", "ornis-admins"], "name": "Ana", "email": "ana@example.com",
    });
    change(&mut claims);
    claims
}

fn keys(keys: &[Value]) -> Keys {
    Keys::read(json!({ "keys": keys }).to_string().as_bytes()).expect("keys")
}

fn verify(keys: &Keys, token: &str) -> Result<Identity, TokenRefused> {
    let expected = ornis_identity::Expected {
        issuer: ISSUER,
        client: CLIENT,
        nonce: "n",
        groups_claim: "groups",
        now: now(),
    };
    keys.verify(token, expected)
}

#[test]
fn idp_2_2_a_token_is_taken_only_of_that_issuer_for_that_client_and_that_sign_in() {
    let signer = Signer::new();
    let known = keys(&[signer.key("one")]);
    let identity = verify(&known, &signer.token("one", &claims(|_| ()))).expect("taken");
    assert_eq!(identity.sign_in.subject, "person-7");
    assert_eq!(
        identity.groups,
        Some(vec!["staff".to_owned(), "ornis-admins".to_owned()])
    );
    assert_eq!(
        (identity.session.as_deref(), identity.name.as_deref()),
        (Some("s-1"), Some("Ana"))
    );
    let confirmed = confirms(
        Provider::Company,
        &identity.sign_in,
        (ISSUER, "person-7"),
        now(),
        now(),
        false,
    );
    assert_eq!(confirmed, Ok(()));

    let refused: [&dyn Fn(&mut Value); 12] = [
        &|claims| claims["iss"] = json!("https://login.example.com/company/"),
        &|claims| claims["aud"] = json!("nucifraga"),
        &|claims| claims["aud"] = json!([CLIENT, "nucifraga"]),
        &|claims| claims["azp"] = json!("nucifraga"),
        &|claims| claims["nonce"] = json!("another"),
        &|claims| claims["nonce"] = Value::Null,
        &|claims| claims["exp"] = json!(1_799_999_700_u64),
        &|claims| claims["iat"] = json!(1_800_000_301_u64),
        &|claims| claims["exp"] = json!(u64::MAX),
        &|claims| claims["auth_time"] = json!(u64::MAX),
        &|claims| claims["sub"] = json!(""),
        &|claims| claims["sub"] = Value::Null,
    ];
    for (number, change) in refused.into_iter().enumerate() {
        let token = signer.token("one", &claims(|claims| change(claims)));
        assert_eq!(verify(&known, &token), Err(TokenRefused::Wrong), "{number}");
    }
    let several = signer.token(
        "one",
        &claims(|claims| {
            claims["aud"] = json!([CLIENT, "nucifraga"]);
            claims["azp"] = json!(CLIENT);
        }),
    );
    assert!(verify(&known, &several).is_ok());
    let without = signer.token(
        "one",
        &claims(|claims| {
            claims.as_object_mut().expect("an object").remove("groups");
        }),
    );
    assert_eq!(
        verify(&known, &without).expect("taken").groups,
        None,
        "case 15 of access.md"
    );
}

/// The last instant that the clock of a computer has: nothing is added to it, whatever the provider says.
#[test]
fn idp_2_2_a_token_of_the_end_of_time_stops_nothing() {
    let signer = Signer::new();
    let known = keys(&[signer.key("one")]);
    let last = json!(i64::MAX);
    let later = signer.token("one", &claims(|claims| claims["iat"] = last.clone()));
    assert_eq!(verify(&known, &later), Err(TokenRefused::Wrong));
    let ends = signer.token(
        "one",
        &claims(|claims| {
            claims["exp"] = last.clone();
            claims["auth_time"] = last.clone();
        }),
    );
    if let Ok(identity) = verify(&known, &ends) {
        for provider in [Provider::Company, Provider::Bundled] {
            let person = (ISSUER, "person-7");
            assert!(confirms(provider, &identity.sign_in, person, now(), now(), false).is_err());
        }
    }
}

/// What a person who writes a token by itself tries.
#[test]
fn idp_2_2_a_token_that_no_key_of_the_provider_signed_is_refused() {
    let (signer, stranger) = (Signer::new(), Signer::new());
    let known = keys(&[signer.key("one"), Signer::new().key("two")]);
    let right = signer.token("one", &claims(|_| ()));
    assert_eq!(
        verify(&known, &stranger.token("one", &claims(|_| ()))),
        Err(TokenRefused::Wrong)
    );
    assert_eq!(
        verify(&known, &signer.token("three", &claims(|_| ()))),
        Err(TokenRefused::UnknownKey)
    );
    let parts: Vec<&str> = right.split('.').collect();
    let encoded = |value: &Value| base64url(value.to_string().as_bytes());
    // Without a signature, and with the public key as if it were a shared secret.
    for algorithm in ["none", "HS256", "RS256", "ES384"] {
        let head = encoded(&json!({ "alg": algorithm, "kid": "one" }));
        for token in [
            format!("{head}.{}.", parts[1]),
            format!("{head}.{}.{}", parts[1], parts[2]),
        ] {
            assert!(verify(&known, &token).is_err(), "{algorithm}");
        }
    }
    let raised = encoded(&claims(|claims| claims["groups"] = json!(["ornis-admins"])));
    for token in [
        "",
        "a",
        "a.b.c",
        &format!("{}.{raised}.{}", parts[0], parts[2]),
        &right[..right.len() - 4],
    ] {
        assert!(verify(&known, token).is_err());
    }
    // A key only for encryption, or a shared one, is no key.
    let mut encryption = signer.key("one");
    encryption["use"] = json!("enc");
    for key in [
        encryption,
        json!({ "kty": "oct", "k": "c2VjcmV0", "kid": "one" }),
        json!({ "kty": "new" }),
        json!(7),
    ] {
        assert!(Keys::read(json!({ "keys": [key] }).to_string().as_bytes()).is_none());
    }
}

#[test]
fn idp_7_1_the_sign_in_has_a_state_a_nonce_and_pkce_and_asks_again_to_confirm() {
    let signer = Signer::new();
    let mut party = party(&signer);
    let attempt = Attempt::draw(&CountingRandomness::starting_at(0)).expect("randomness");
    let address = party.address(&attempt, true);
    let (page, query) = address.split_once('?').expect("a query");
    assert_eq!(page, "https://login.example.com/company/authorize");
    let value = |name: &str| query_value(query, name);
    assert_eq!(value("tenant").as_deref(), Some("7"), "its own query stays");
    assert_eq!(value("max_age").as_deref(), Some("0"));
    assert_eq!(value("code_challenge_method").as_deref(), Some("S256"));
    assert_eq!(value("redirect_uri").as_deref(), Some(RETURNS));
    assert!(!party.address(&attempt, false).contains("max_age"));

    let nonce = value("nonce").expect("a nonce");
    let token = signer.token("one", &claims(|claims| claims["nonce"] = json!(nonce)));
    let challenge = value("code_challenge").expect("a challenge");
    let send = |address: &HttpsAddress, request: &Request| {
        assert_eq!(address.as_str(), "https://login.example.com/company/token");
        let body = String::from_utf8(request.body.clone()).expect("a form");
        let verifier = query_value(&body, "code_verifier").expect("a verifier");
        assert_eq!(code_challenge(&verifier), challenge);
        assert_eq!(
            query_value(&body, "client_secret").as_deref(),
            Some("the-secret-of-the-client")
        );
        said(200, &json!({ "id_token": token, "access_token": "unused" }))
    };
    let state = attempt.state.expose().to_owned();
    let identity = party
        .finish(&attempt, (&state, Some("c")), &send, now())
        .expect("signed in")
        .identity;
    assert_eq!(identity.sign_in.subject, "person-7");
    // Case 14 of `console.md`: the return of another browser asks nothing.
    let never = |_: &HttpsAddress, _: &Request| -> Result<Answer, NoAnswer> { unreachable!("nothing is asked") };
    assert_eq!(
        party
            .finish(&attempt, ("other", Some("c")), &never, now())
            .expect_err("refused"),
        SignInError::OtherState
    );
    let silent = |_: &HttpsAddress, _: &Request| Err(NoAnswer::Silent);
    assert_eq!(
        party
            .finish(&attempt, (&state, Some("c")), &silent, now())
            .expect_err("silent"),
        SignInError::Unreachable
    );
    let no = |_: &HttpsAddress, _: &Request| said(400, &json!({ "error": "invalid_grant" }));
    assert_eq!(
        party
            .finish(&attempt, (&state, Some("c")), &no, now())
            .expect_err("refused"),
        SignInError::Refused
    );
}

#[test]
fn idp_2_2_the_keys_are_read_again_when_the_provider_changed_them() {
    let (old, new) = (Signer::new(), Signer::new());
    let mut party = party(&old);
    let attempt = Attempt::draw(&CountingRandomness::starting_at(0)).expect("randomness");
    let nonce = attempt.nonce.expose().to_owned();
    let token = new.token("later", &claims(|claims| claims["nonce"] = json!(nonce)));
    let published = json!({ "keys": [old.key("one"), new.key("later")] });
    let send = |address: &HttpsAddress, _: &Request| {
        let is_keys = address.host.to_string() == "keys.example.com";
        said(
            200,
            &if is_keys {
                published.clone()
            } else {
                json!({ "id_token": token })
            },
        )
    };
    let state = attempt.state.expose().to_owned();
    assert!(party.finish(&attempt, (&state, Some("c")), &send, now()).is_ok());
}

#[test]
fn sec_5_3_the_digest_of_the_keys_changes_only_with_a_key() {
    let (one, other) = (Signer::new(), Signer::new());
    let digest = |keys: Value| digest_of_keys(json!({ "keys": keys }).to_string().as_bytes());
    let both = digest(json!([one.key("one"), other.key("two")]));
    assert_eq!(both, digest(json!([other.key("two"), one.key("one")])), "in any order");
    assert!(both.as_ref().is_some_and(|digest| digest.len() == 43));
    for another in [json!([one.key("one")]), json!([one.key("one"), other.key("three")])] {
        assert_ne!(digest(another), both);
    }
    assert_eq!(
        (digest(json!([])), digest_of_keys(b"{}"), digest_of_keys(b"no")),
        (None, None, None)
    );
}

/// Case 15b of `console.md`: what a renewal asks, and whose token it takes.
#[test]
fn adm_1_4_a_sign_in_is_renewed_with_its_refresh_token_and_lasts_as_the_provider_says() {
    let signer = Signer::new();
    let mut party = party(&signer);
    let attempt = Attempt::draw(&CountingRandomness::starting_at(0)).expect("randomness");
    let (state, nonce) = (attempt.state.expose().to_owned(), attempt.nonce.expose().to_owned());
    let token = |change: &dyn Fn(&mut Value)| signer.token("one", &claims(|claims| change(claims)));
    let mine = token(&|claims| claims["nonce"] = json!(nonce));
    let mut signed_in = |more: Value| {
        let mut answer = json!({ "id_token": mine });
        answer
            .as_object_mut()
            .expect("an object")
            .extend(more.as_object().expect("an object").clone());
        let send = |_: &HttpsAddress, _: &Request| said(200, &answer);
        party
            .finish(&attempt, (&state, Some("c")), &send, now())
            .expect("signed in")
    };
    assert_eq!(signed_in(json!({ "expires_in": 77 })).lasts.as_secs(), 77);
    let without = signed_in(json!({}));
    let ends = without.identity.ends.duration_since(now()).expect("later");
    assert_eq!((without.lasts, without.renewal.is_none()), (ends, true));
    let renewal = signed_in(json!({ "refresh_token": "r1" })).renewal.expect("one");
    assert!(!format!("{renewal:?}").contains("r1"));

    let mut renew = |answer: Value| {
        let send = |_: &HttpsAddress, request: &Request| {
            let body = String::from_utf8(request.body.clone()).expect("a form");
            let value = |name: &str| query_value(&body, name);
            assert_eq!(
                (value("grant_type").as_deref(), value("refresh_token").as_deref()),
                (Some("refresh_token"), Some("r1"))
            );
            assert!(value("scope").is_none() && value("client_secret").is_some());
            said(200, &answer)
        };
        party.renew(&renewal, &send, now())
    };
    // The renewed token may say no nonce, and never another one.
    let plain = token(&|claims| claims["nonce"] = Value::Null);
    assert!(renew(json!({ "id_token": plain })).expect("renewed").renewal.is_some());
    assert!(renew(json!({ "id_token": mine, "refresh_token": "r2" })).is_ok());
    let other = token(&|claims| claims["nonce"] = json!("another"));
    assert!(renew(json!({ "id_token": other })).is_err());
    // Without an ID token nobody knows whose roles they are.
    assert_eq!(
        renew(json!({ "access_token": "a" })).expect_err("refused"),
        SignInError::Refused
    );
}

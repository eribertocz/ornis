//! A company provider (IDP-2, IDP-7.2): its recognition with hostile documents, its tokens and its clients.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use ornis_access::{Provider, confirms};
use ornis_configuration::HttpsAddress;
use ornis_findings::Code;
use ornis_identity::encoding::{base64url, code_challenge, query_value};
use ornis_identity::exchange::{Answer, AnyProvider, NoAnswer, Request};
use ornis_identity::{
    Attempt, Client, ClientFailed, Discovered, Document, Identity, Keys, NotRecognized, OtherWay, RelyingParty,
    Required, Secret, SignInError, TokenRefused, checklist, is_allowed, recognize, test_client,
};
use ornis_random::CountingRandomness;
use serde_json::{Value, json};
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

const ISSUER: &str = "https://login.example.com/company";
const CLIENT: &str = "ceyx-at-the-company";
const RETURNS: &str = "https://office.example/signin/return";

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

struct Signer(EcdsaKeyPair);

impl Signer {
    fn new() -> Self {
        let made = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).expect("a key");
        Self(made)
    }

    fn key(&self, name: &str) -> Value {
        let point = self.0.public_key().as_ref();
        json!({
            "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": name,
            "x": base64url(&point[1..33]), "y": base64url(&point[33..65]),
        })
    }

    fn token(&self, name: &str, claims: &Value) -> String {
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

fn document() -> Value {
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

type Script = dyn Fn(&HttpsAddress, &Request) -> Result<Answer, NoAnswer> + Sync;

/// A network of invented providers: every host has the addresses that a test gives.
struct Network<'a> {
    script: &'a Script,
    addresses: Vec<(&'static str, &'static str)>,
    asked: Mutex<Vec<String>>,
}

impl<'a> Network<'a> {
    fn new(script: &'a Script) -> Self {
        Self {
            script,
            addresses: Vec::new(),
            asked: Mutex::default(),
        }
    }

    fn asked(&self) -> Vec<String> {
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

fn said(status: u16, body: &Value) -> Result<Answer, NoAnswer> {
    Ok(Answer {
        status,
        headers: Vec::new(),
        body: body.to_string().into_bytes(),
    })
}

/// A right provider, whose document is `document`.
fn provider(document: Value) -> impl Fn(&HttpsAddress, &Request) -> Result<Answer, NoAnswer> + Sync {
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

fn code(result: Result<Discovered, NotRecognized>) -> Code {
    result.expect_err("refused").code()
}

/// Case 1, and what is asked: two addresses, with no credential.
#[test]
fn idp_2_1_idp_2_2_case_1_a_valid_document_is_connected() {
    let script = provider(document());
    let network = Network::new(&script);
    let found = recognize(&network, &format!(" {ISSUER}\n")).expect("recognized");
    assert_eq!(found.issuer, ISSUER);
    assert_eq!(
        network.asked(),
        [
            "GET login.example.com/company/.well-known/openid-configuration [accept]",
            "GET keys.example.com/company.json [accept]"
        ]
    );
}

/// Case 2 and the part of case 4b about the final `/`.
#[test]
fn idp_2_2_case_2_case_4b_the_issuer_is_the_address_one_final_slash_apart() {
    let of = |issuer: &str, address: &str| {
        let mut document = document();
        document["issuer"] = json!(issuer);
        let script = provider(document);
        recognize(&Network::new(&script), address)
    };
    let with_end = format!("{ISSUER}/");
    for (issuer, address) in [
        (ISSUER, with_end.as_str()),
        (with_end.as_str(), ISSUER),
        (&with_end, &with_end),
    ] {
        // The text of the document is what every module receives, exactly.
        assert_eq!(of(issuer, address).expect("recognized").issuer, issuer);
    }
    for issuer in [
        "https://other.example.com/company",
        "https://login.example.com/company//",
        "https://LOGIN.example.com/company",
        "https://login.example.com:443/company",
        "https://login.example.com/Company",
        "",
    ] {
        assert_eq!(code(of(issuer, ISSUER)), Code::IssuerMismatch, "{issuer}");
    }
}

/// Case 3, and every other address that is refused.
#[test]
fn idp_2_1_case_3_an_address_that_is_not_https_or_of_this_computer_is_refused() {
    let script = provider(document());
    let network = Network::new(&script);
    for address in [
        "http://login.example.com/company",
        "https://127.0.0.1",
        "https://127.9.9.9/x",
        "https://[::1]:8443",
        "https://[::ffff:127.0.0.1]",
        "https://[::ffff:169.254.169.254]",
        "https://[64:ff9b::7f00:1]",
        "https://0.0.0.0",
        "https://0.1.2.3",
        "https://169.254.169.254/latest",
        "https://[fe80::1]",
        "https://[::]",
        "https://224.0.0.1",
        "https://[ff02::1]",
        "https://person@login.example.com",
        "https://login.example.com/?next=x",
        "ftp://login.example.com",
        "login.example.com",
        "",
    ] {
        assert_eq!(
            code(recognize(&network, address)),
            Code::ProviderAddressRefused,
            "{address}"
        );
    }
    assert!(network.asked().is_empty(), "nothing was sent");
    for allowed in ["10.1.2.3", "192.168.1.4", "203.0.113.9", "2001:db8::1", "fd00::1"] {
        assert!(is_allowed(allowed.parse().expect("an address")), "{allowed}");
    }
}

/// Case 4b: the second host, that of the keys, resolves to this computer.
#[test]
fn idp_2_1_case_4b_a_later_answer_of_the_names_is_checked_too() {
    let script = provider(document());
    let mut network = Network::new(&script);
    network.addresses = vec![("keys.example.com", "127.0.0.1")];
    assert_eq!(code(recognize(&network, ISSUER)), Code::ProviderAddressRefused);
    assert_eq!(network.asked().len(), 1);
}

/// Case 4 and the rest of case 4b: whatever answers there, the installation goes on with three ways.
#[test]
fn idp_2_3_case_4_what_is_not_a_provider_blocks_nothing() {
    let answers: [&Script; 6] = [
        &|_, _| said(404, &json!({})),
        &|_, _| {
            let mut answer = said(302, &document())?;
            answer
                .headers
                .push(("location".to_owned(), "https://elsewhere.example".to_owned()));
            Ok(answer)
        },
        &|_, _| Err(NoAnswer::TooLong),
        &|_, _| Err(NoAnswer::Silent),
        &|_, _| said(200, &json!("<html>")),
        &|address, _| {
            said(
                200,
                &if address.path.ends_with(".json") {
                    json!({"keys": []})
                } else {
                    document()
                },
            )
        },
    ];
    for (number, script) in answers.into_iter().enumerate() {
        let network = Network::new(script);
        assert_eq!(code(recognize(&network, ISSUER)), Code::NotOidc, "{number}");
        assert!(network.asked().iter().all(|asked| !asked.contains("elsewhere")));
    }
    assert_eq!(OtherWay::ALL, [OtherWay::Bundled, OtherWay::Modern, OtherWay::Bridge]);
}

#[test]
fn idp_2_2_a_document_without_what_the_standard_asks_is_not_one() {
    let right = document();
    assert!(Document::read(right.to_string().as_bytes()).is_some());
    let changed = |name: &str, value: Value| {
        let mut document = document();
        document[name] = value;
        Document::read(document.to_string().as_bytes()).is_none()
    };
    for name in ["issuer", "authorization_endpoint", "token_endpoint", "jwks_uri"] {
        assert!(changed(name, Value::Null) && changed(name, json!(7)), "{name}");
    }
    assert!(changed("response_types_supported", json!(["id_token"])));
    assert!(changed("id_token_signing_alg_values_supported", json!([])));
    for address in [
        "http://login.example.com/a",
        "javascript:alert(1)",
        "https://a@b.example",
        "https://x.example/#a",
        "https://x.example/ a",
    ] {
        assert!(changed("authorization_endpoint", json!(address)), "{address}");
        assert!(changed("end_session_endpoint", json!(address)), "{address}");
    }
}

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

fn party(signer: &Signer) -> RelyingParty {
    let document = json!({ "keys": [signer.key("one")] });
    let script = move |address: &HttpsAddress, _: &Request| {
        said(
            200,
            &if address.host.to_string() == "keys.example.com" {
                document.clone()
            } else {
                self::document()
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
    let identity = party.finish(&attempt, (&state, "c"), &send, now()).expect("signed in");
    assert_eq!(identity.sign_in.subject, "person-7");
    // Case 14 of `console.md`: the return of another browser asks nothing.
    let never = |_: &HttpsAddress, _: &Request| -> Result<Answer, NoAnswer> { unreachable!("nothing is asked") };
    assert_eq!(
        party
            .finish(&attempt, ("other", "c"), &never, now())
            .expect_err("refused"),
        SignInError::OtherState
    );
    let silent = |_: &HttpsAddress, _: &Request| Err(NoAnswer::Silent);
    assert_eq!(
        party
            .finish(&attempt, (&state, "c"), &silent, now())
            .expect_err("silent"),
        SignInError::Unreachable
    );
    let no = |_: &HttpsAddress, _: &Request| said(400, &json!({ "error": "invalid_grant" }));
    assert_eq!(
        party.finish(&attempt, (&state, "c"), &no, now()).expect_err("refused"),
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
    assert!(party.finish(&attempt, (&state, "c"), &send, now()).is_ok());
}

fn ceyx() -> Client {
    Client {
        identifier: "ceyx".to_owned(),
        returns: vec![RETURNS.to_owned()],
        sign_out_returns: vec!["https://office.example/".to_owned()],
        sign_out_notice: Some("https://office.example/notice".to_owned()),
        secret: None,
        interface: None,
    }
}

#[test]
fn idp_7_2_the_checklist_has_every_value_to_create() {
    let list = checklist(&ceyx(), true, "roles");
    assert_eq!(
        list,
        [
            Required::Kind { has_secret: false },
            Required::CodeWithPkce,
            Required::Return(RETURNS.to_owned()),
            Required::SignOutReturn("https://office.example/".to_owned()),
            Required::SignOutNotice("https://office.example/notice".to_owned()),
            Required::OfflineAccess,
            Required::GroupsClaim("roles".to_owned()),
        ]
    );
}

/// Case 13: the client that is missing, or wrong in any value.
#[test]
fn idp_7_2_case_13_a_client_that_is_missing_fails_its_test() {
    let provider = party(&Signer::new()).provider;
    let secret = Secret::new("the-secret-of-the-client");
    // A provider that knows one client, its address and its secret.
    let company = |address: &HttpsAddress, request: &Request| {
        if address.path.ends_with("/token") {
            let is_right = request.headers.iter().any(|(name, value)| {
                name == "authorization" && value == "Basic Y2V5eC1hdC10aGUtY29tcGFueTp0aGUtc2VjcmV0LW9mLXRoZS1jbGllbnQ="
            });
            return said(
                if is_right { 400 } else { 401 },
                &json!({ "error": if is_right { "invalid_grant" } else { "invalid_client" } }),
            );
        }
        let query = request.target.split_once('?').expect("a query").1;
        let value = |name: &str| query_value(query, name).unwrap_or_default();
        assert_eq!((value("prompt"), value("tenant")), ("none".to_owned(), "7".to_owned()));
        if value("client_id") != CLIENT || value("redirect_uri") != RETURNS {
            return said(200, &json!("a page that says that the client is not known"));
        }
        let mut answer = said(303, &json!({}))?;
        let location = format!("{RETURNS}?error=login_required&state={}", value("state"));
        answer.headers.push(("location".to_owned(), location));
        Ok(answer)
    };
    let network = Network::new(&company);
    let test = |client: &str, secret: Option<&Secret>, returns: &str| {
        test_client(&network, &provider, (client, secret), returns, &is_allowed)
    };
    assert_eq!(test(CLIENT, None, RETURNS), Ok(()));
    assert_eq!(test(CLIENT, Some(&secret), RETURNS), Ok(()));
    assert_eq!(test("missing", None, RETURNS), Err(ClientFailed::Unknown));
    assert_eq!(
        test(CLIENT, None, "https://office.example/other"),
        Err(ClientFailed::Unknown)
    );
    assert_eq!(
        test(CLIENT, Some(&Secret::new("another")), RETURNS),
        Err(ClientFailed::Secret)
    );
    assert_eq!(ClientFailed::Unknown.code(), Code::ClientFailed);

    let elsewhere: [&Script; 3] = [
        &|_, request| {
            let state = query_value(request.target.split_once('?').expect("a query").1, "state").expect("a state");
            let mut answer = said(302, &json!({}))?;
            let location = format!("https://elsewhere.example/?error=login_required&state={state}");
            answer.headers.push(("location".to_owned(), location));
            Ok(answer)
        },
        &|_, _| {
            let mut answer = said(302, &json!({}))?;
            answer
                .headers
                .push(("location".to_owned(), format!("{RETURNS}?error=invalid_request")));
            Ok(answer)
        },
        &|_, _| Err(NoAnswer::Silent),
    ];
    let results = elsewhere.map(|script| {
        test_client(&Network::new(script), &provider, (CLIENT, None), RETURNS, &is_allowed).expect_err("failed")
    });
    assert_eq!(
        results,
        [ClientFailed::Unknown, ClientFailed::Unknown, ClientFailed::Unreachable]
    );
}

//! A company provider (IDP-2, IDP-7.2): its recognition with hostile documents, its tokens and its clients.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/company.rs"]
mod company;

use company::*;
use ornis_configuration::HttpsAddress;
use ornis_findings::Code;
use ornis_identity::encoding::query_value;
use ornis_identity::exchange::{NoAnswer, Request};
use ornis_identity::{
    Client, ClientFailed, Discovered, Document, NotRecognized, OtherWay, Required, Secret, checklist, is_allowed,
    recognize, test_client,
};
use serde_json::{Value, json};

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
fn ceyx() -> Client {
    Client {
        identifier: "ceyx".to_owned(),
        returns: vec![RETURNS.to_owned()],
        sign_out_returns: vec!["https://office.example/".to_owned()],
        sign_out_notice: Some("https://office.example/notice".to_owned()),
        secret: None,
        interface: None,
        scopes: Vec::new(),
        offline_access: true,
    }
}

#[test]
fn idp_7_2_the_checklist_has_every_value_to_create() {
    let list = checklist(&ceyx(), "roles");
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

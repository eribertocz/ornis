//! The test client (PRT-3.4) and the root pages (PRT-4.1).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_practical_test::oidc::{
    CLIENT_ID, SCOPES, authorization_address, base64url, code_challenge, form, from_base64url, query_value,
};
use ornis_practical_test::result_page::SignIn;
use ornis_practical_test::test_client::Endpoints;
use serde_json::json;

fn id_token(claims: &serde_json::Value) -> String {
    format!(
        "{}.{}.signature",
        base64url(br#"{"alg":"ES256"}"#),
        base64url(claims.to_string().as_bytes())
    )
}

#[test]
fn prt_3_4_the_sign_in_asks_for_a_code_with_pkce_s256_max_age_0_and_the_scopes() {
    let address = authorization_address(
        "https://office-id.local:8443/authorize",
        "https://office.local/callback",
        "state-1",
        "nonce-1",
        "verifier-1",
    );
    let (endpoint, query) = address.split_once('?').expect("a query");
    assert_eq!(endpoint, "https://office-id.local:8443/authorize");
    for (name, value) in [
        ("response_type", "code"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", "https://office.local/callback"),
        ("scope", SCOPES),
        ("state", "state-1"),
        ("nonce", "nonce-1"),
        ("code_challenge_method", "S256"),
        ("max_age", "0"),
    ] {
        assert_eq!(query_value(query, name).as_deref(), Some(value), "{name}");
    }
    assert_eq!(query_value(query, "code_challenge"), Some(code_challenge("verifier-1")));
    assert_eq!(SCOPES, "openid profile groups offline_access");
}

#[test]
fn prt_3_4_the_code_challenge_is_the_s256_of_rfc_7636() {
    assert_eq!(
        code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    assert_eq!(
        from_base64url(&base64url(b"any bytes \x00\xff")),
        Some(b"any bytes \x00\xff".to_vec())
    );
    assert_eq!(form(&[("a b", "c&d")]), "a%20b=c%26d");
}

#[test]
fn prt_3_4_the_page_shows_the_six_names_with_groups_in_the_order_of_the_token() {
    let tokens = json!({
        "access_token": "invented-access-token",
        "refresh_token": "invented-refresh-token",
        "id_token": id_token(&json!({"sub": "person-1", "auth_time": 1800000000, "groups": ["ornis-test", "b", "a"], "email": "x@example.com"})),
        "expires_in": 300,
        "scope": "openid profile groups offline_access",
    });
    let sign_in = SignIn::from_tokens(&tokens, true).expect("a sign-in");
    assert_eq!(
        sign_in,
        SignIn {
            sub: "person-1".to_owned(),
            auth_time: "1800000000".to_owned(),
            groups: "ornis-test b a".to_owned(),
            scope: "openid profile groups offline_access".to_owned(),
            expires_in: "300".to_owned(),
            introspection: "yes".to_owned(),
        }
    );
    let page = sign_in.page();
    for name in ["sub", "auth_time", "groups", "scope", "expires_in", "introspection"] {
        assert!(page.contains(&format!("<dt>{name}</dt>")), "{name}");
    }
    for hidden in [
        "invented-access-token",
        "invented-refresh-token",
        "x@example.com",
        "ES256",
    ] {
        assert!(!page.contains(hidden), "{hidden}");
    }
}

#[test]
fn prt_3_4_introspection_is_no_unless_the_candidate_answers_active() {
    let tokens = json!({"id_token": id_token(&json!({"sub": "person-1"})), "expires_in": 300});
    assert_eq!(
        SignIn::from_tokens(&tokens, false).expect("a sign-in").introspection,
        "no"
    );
    assert_eq!(SignIn::from_tokens(&json!({}), true), None);
}

#[test]
fn prt_3_4_expires_in_is_exp_minus_iat_of_a_jwt_access_token_and_the_token_answer_otherwise() {
    let id = id_token(&json!({"sub": "person-1"}));
    let jwt = id_token(&json!({"iat": 1800000000, "exp": 1800003600}));
    let expires_in = |tokens: serde_json::Value| SignIn::from_tokens(&tokens, true).expect("a sign-in").expires_in;
    assert_eq!(
        expires_in(json!({"id_token": id, "access_token": jwt, "expires_in": 3599})),
        "3600"
    );
    for access_token in [
        json!("opaque-access-token"),
        json!(id_token(&json!({"exp": 1800003600}))),
        json!(id_token(&json!({"iat": 1800000000}))),
        json!(id_token(&json!({"iat": "1800000000", "exp": 1800003600}))),
        json!(null),
    ] {
        assert_eq!(
            expires_in(json!({"id_token": id, "access_token": access_token, "expires_in": 3599})),
            "3599"
        );
    }
}

#[test]
fn prt_3_4_the_endpoints_come_from_the_discovery_document_of_the_candidate() {
    let origin = "https://office-id.local:8443";
    let discovery = json!({
        "authorization_endpoint": "https://office-id.local:8443/authorize",
        "token_endpoint": "https://office-id.local:8443/api/oidc/token",
        "introspection_endpoint": "https://office-id.local:8443/api/oidc/introspect",
    });
    assert_eq!(
        Endpoints::from_discovery(&discovery, origin),
        Some(Endpoints {
            authorization: "https://office-id.local:8443/authorize".to_owned(),
            token: "/api/oidc/token".to_owned(),
            introspection: Some("/api/oidc/introspect".to_owned()),
        })
    );
    let elsewhere = json!({"authorization_endpoint": "x", "token_endpoint": "https://other.example/token"});
    assert_eq!(Endpoints::from_discovery(&elsewhere, origin), None);
}

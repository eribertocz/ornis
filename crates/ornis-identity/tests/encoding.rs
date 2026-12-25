//! The text forms of OpenID Connect.

use ornis_identity::encoding::{base64url, code_challenge, form, from_base64url, query_value};

#[test]
fn idp_7_4_the_code_challenge_is_the_s256_of_rfc_7636() {
    assert_eq!(
        code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    assert_eq!(
        from_base64url(&base64url(b"any bytes \x00\xff")),
        Some(b"any bytes \x00\xff".to_vec())
    );
    assert_eq!(form(&[("a b", "c&d")]), "a%20b=c%26d");
    assert_eq!(query_value("a%20b=c%26d&e=f+g", "e").as_deref(), Some("f g"));
}

//! The pieces of the sign-in of the test client (PRT-3.4): PKCE `S256`, the address of the
//! authorization with `max_age=0`, the exchange of the code, the claims of the ID token, the
//! introspection and the page of the result.

use crate::randomness::Randomness;
use ornis_identity::encoding::{base64url, code_challenge, form, from_base64url};
use serde_json::Value;

/// The client of the test (PRT-3.4).
pub const CLIENT_ID: &str = "ornis-practical-test";
/// The scopes the test client asks for (PRT-3.4).
pub const SCOPES: &str = "openid profile groups offline_access";

/// A random text of `length` bytes in base64url, or `None` when the randomness failed.
pub fn random_text(randomness: &dyn Randomness, length: usize) -> Option<String> {
    let mut bytes = vec![0; length];
    randomness.fill(&mut bytes).then(|| base64url(&bytes))
}

/// The address of the authorization of the candidate for one sign-in (PRT-3.4, M15, M17).
pub fn authorization_address(endpoint: &str, redirect: &str, state: &str, nonce: &str, verifier: &str) -> String {
    let challenge = code_challenge(verifier);
    let query = form(&[
        ("response_type", "code"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", redirect),
        ("scope", SCOPES),
        ("state", state),
        ("nonce", nonce),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("max_age", "0"),
    ]);
    let separator = if endpoint.contains('?') { '&' } else { '?' };
    format!("{endpoint}{separator}{query}")
}

/// The claims of an ID token. It is read without checking its signature: it comes straight from
/// the token endpoint of the candidate over TLS (OpenID Connect Core, 3.1.3.7).
pub fn id_token_claims(id_token: &str) -> Option<Value> {
    let payload = id_token.split('.').nth(1)?;
    serde_json::from_slice(&from_base64url(payload)?).ok()
}

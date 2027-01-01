//! The ID token that a browser brings (IDP-2.2): on any bytes it never panics, and no token that the one key of the
//! provider did not sign is ever taken.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_identity::{Expected, Keys};
use std::time::{Duration, SystemTime};

/// The public key of RFC 7515, A.3, whose private one signs nothing here.
const KEYS: &str = r#"{"keys":[{"kty":"EC","crv":"P-256","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU","y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0"}]}"#;

fuzz_target!(|data: &[u8]| {
    let Ok(token) = std::str::from_utf8(data) else { return };
    let expected = Expected {
        issuer: "https://login.example.com",
        client: "a",
        nonce: "n",
        groups_claim: "groups",
        now: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
    };
    let keys = Keys::read(KEYS.as_bytes()).expect("the key of the RFC");
    // Its payload is not a set of claims, so not even the token of the RFC is one.
    assert!(keys.verify(token, expected).is_err() && keys.verify_renewed(token, expected).is_err());
    // The same token with keys that the bytes themselves bring.
    if let Some((keys, token)) = token.split_once('\n')
        && let Some(keys) = Keys::read(keys.as_bytes())
    {
        let _taken = keys.verify(token, expected);
    }
});

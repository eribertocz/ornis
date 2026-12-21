//! The pieces of the sign-in of the test client (PRT-3.4): PKCE `S256`, the address of the
//! authorization with `max_age=0`, the exchange of the code, the claims of the ID token, the
//! introspection and the page of the result.

use crate::randomness::Randomness;
use aws_lc_rs::digest::{SHA256, digest};
use serde_json::Value;

/// The client of the test (PRT-3.4).
pub const CLIENT_ID: &str = "ornis-practical-test";
/// The scopes the test client asks for (PRT-3.4).
pub const SCOPES: &str = "openid profile groups offline_access";

/// The alphabet of base64url without padding (RFC 4648, section 5).
const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// `bytes` in base64url without padding.
pub fn base64url(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let value = chunk.iter().enumerate().fold(0u32, |value, (index, byte)| {
            value | (u32::from(*byte) << (16 - 8 * index))
        });
        for index in 0..=chunk.len() {
            let sextet = (value >> (18 - 6 * index)) & 0x3F;
            text.push(char::from(BASE64URL[sextet as usize]));
        }
    }
    text
}

/// The bytes of a base64url text without padding; `None` for any other text.
pub fn from_base64url(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    let mut value = 0u32;
    let mut bits = 0u32;
    for character in text.bytes() {
        let sextet = BASE64URL.iter().position(|known| *known == character)?;
        value = (value << 6) | u32::try_from(sextet).ok()?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from((value >> bits) & 0xFF).ok()?);
        }
    }
    Some(bytes)
}

/// A random text of `length` bytes in base64url, or `None` when the randomness failed.
pub fn random_text(randomness: &dyn Randomness, length: usize) -> Option<String> {
    let mut bytes = vec![0; length];
    randomness.fill(&mut bytes).then(|| base64url(&bytes))
}

/// The code challenge `S256` of `verifier` (RFC 7636).
pub fn code_challenge(verifier: &str) -> String {
    base64url(digest(&SHA256, verifier.as_bytes()).as_ref())
}

/// `text` encoded for a query or a form (RFC 3986 unreserved characters kept).
pub fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// The pairs encoded as `application/x-www-form-urlencoded`.
pub fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| format!("{}={}", percent_encode(name), percent_encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// The value of `name` in the query `query`, decoded.
pub fn query_value(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (key == name).then(|| percent_decode(value))
    })
}

/// A query value decoded: `+` is a space and `%XX` a byte.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok());
        match (bytes[index], hex.and_then(|pair| u8::from_str_radix(pair, 16).ok())) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (b'+', _) => {
                decoded.push(b' ');
                index += 1;
            }
            (byte, _) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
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

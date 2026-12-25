//! The directory of an authority (RFC 8555, 7.1.1): the addresses where each thing is asked.

use crate::AcmeError;
use ornis_configuration::HttpsAddress;
use serde::Deserialize;
use serde_json::Value;

/// What a directory holds that `ornis` reads.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    new_nonce: String,
    new_account: String,
    new_order: String,
    new_authz: Option<String>,
    revoke_cert: Option<String>,
    key_change: Option<String>,
    renewal_info: Option<String>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    terms_of_service: Option<String>,
}

/// A directory whose every address may be asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Directory {
    /// The address of the terms, only to be shown: `ornis` never opens it.
    pub terms: Option<String>,
    /// Where the window of a renewal is asked, when the authority offers it.
    pub renewal: Option<HttpsAddress>,
}

/// The address `text`, when it is `https` and of the same host and port as `authority` (NET-3.9), and one that a request
/// can be made for.
pub(crate) fn own_address(authority: &HttpsAddress, text: &str) -> Option<HttpsAddress> {
    let address = HttpsAddress::parse(text).filter(|_| text.parse::<http::Uri>().is_ok())?;
    ((&address.host, address.port) == (&authority.host, authority.port)).then_some(address)
}

/// Whether every address that `body`, an answer of `authority`, gives to be asked is its own. The library makes a request
/// of whatever it reads there, and stops the program when it cannot.
pub(crate) fn has_own_addresses(authority: &HttpsAddress, body: &[u8]) -> bool {
    /// The members of RFC 8555 whose value is an address, or a list of them.
    const MEMBERS: [&str; 11] = [
        "authorizations",
        "certificate",
        "finalize",
        "keyChange",
        "newAccount",
        "newAuthz",
        "newNonce",
        "newOrder",
        "renewalInfo",
        "revokeCert",
        "url",
    ];
    fn is_right(authority: &HttpsAddress, value: &Value, is_address: bool) -> bool {
        match value {
            // The library also reads an object that is written as the list of its values, which has no names to look at.
            Value::Array(values) => values
                .iter()
                .all(|value| !value.is_array() && is_right(authority, value, is_address)),
            // What the authority did with a challenge names hosts of others, and nobody reads it.
            Value::Object(members) => members
                .iter()
                .filter(|(name, _)| !matches!(name.as_str(), "validationRecord" | "error"))
                .all(|(name, value)| is_right(authority, value, MEMBERS.contains(&name.as_str()))),
            Value::String(text) => !is_address || own_address(authority, text).is_some(),
            Value::Null | Value::Bool(_) | Value::Number(_) => true,
        }
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(value) => value.is_object() && is_right(authority, &value, false),
        // Without an address only when it is no JSON for the library either, which overlooks more than this: a certificate.
        Err(_) => !matches!(body.trim_ascii_start().first(), Some(b'{' | b'[')),
    }
}

/// Whether `text` is the address of a page with TLS, to be shown: nothing in it ends it or hides a part. A user before the
/// host is refused, because a person reads the first name and the browser opens the second.
fn is_page(text: &str) -> bool {
    const MOST_BYTES: usize = 1_024;
    text.len() <= MOST_BYTES
        && text.strip_prefix("https://").is_some_and(|rest| {
            let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
            !host.is_empty() && !host.contains('@')
        })
        && text
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !b"\"'<>\\`".contains(&byte))
}

impl Directory {
    /// The directory that `bytes` holds, that of `authority`. One with an address of another host, or without TLS, is
    /// refused whole: nothing is asked of it.
    pub fn read(authority: &HttpsAddress, bytes: &[u8]) -> Result<Self, AcmeError> {
        let document: Document = serde_json::from_slice(bytes).map_err(|_| AcmeError::Unreachable)?;
        let asked = [&document.new_nonce, &document.new_account, &document.new_order];
        let others = [
            &document.new_authz,
            &document.revoke_cert,
            &document.key_change,
            &document.renewal_info,
        ];
        let mut all = asked.into_iter().chain(others.into_iter().flatten());
        // The terms are a page for a person, often of another host of the authority.
        let terms = document.meta.terms_of_service.clone();
        let is_shown = terms.as_deref().is_none_or(is_page);
        if !is_shown || !all.all(|address| own_address(authority, address).is_some()) {
            return Err(AcmeError::Refused);
        }
        let renewal = document
            .renewal_info
            .as_deref()
            .and_then(|address| own_address(authority, address));
        Ok(Self { terms, renewal })
    }
}

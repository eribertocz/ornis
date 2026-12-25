//! The directory of an authority (RFC 8555, 7.1.1): the addresses where each thing is asked.

use crate::AcmeError;
use ornis_configuration::HttpsAddress;
use serde::Deserialize;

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

/// The address `text`, when it is `https` and of the same host and port as `authority` (NET-3.9).
pub(crate) fn own_address(authority: &HttpsAddress, text: &str) -> Option<HttpsAddress> {
    let address = HttpsAddress::parse(text)?;
    ((&address.host, address.port) == (&authority.host, authority.port)).then_some(address)
}

/// Whether `text` is the address of a page with TLS, to be shown: nothing in it ends it or hides a part.
fn is_page(text: &str) -> bool {
    const MOST_BYTES: usize = 1_024;
    text.len() <= MOST_BYTES
        && text.strip_prefix("https://").is_some_and(|rest| !rest.is_empty())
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

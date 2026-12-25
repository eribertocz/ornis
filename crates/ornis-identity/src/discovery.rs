//! Recognizing a provider at the address that a person wrote (IDP-2): OpenID Connect Discovery and the keys
//! that it names, and nothing else.

use crate::exchange::{Answer, AnyProvider, LocalProvider, NoAnswer, Request};
use crate::keys::Keys;
use ornis_configuration::HttpsAddress;
use ornis_findings::Code;
use serde::Deserialize;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

/// Where the document is, after the issuer (OpenID Connect Discovery, 4).
const DOCUMENT: &str = "/.well-known/openid-configuration";

/// Why the provider is not used. The installation goes on: three other ways are offered (IDP-2.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRecognized {
    /// No valid document, or keys, within the limits.
    NotOidc,
    /// The document is of another issuer: this one.
    IssuerMismatch(String),
    /// The address is not `https`, or it is one of those that are refused.
    AddressRefused,
}

impl NotRecognized {
    /// Its code.
    pub const fn code(&self) -> Code {
        match self {
            Self::NotOidc => Code::NotOidc,
            Self::IssuerMismatch(_) => Code::IssuerMismatch,
            Self::AddressRefused => Code::ProviderAddressRefused,
        }
    }
}

impl fmt::Display for NotRecognized {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotOidc => "no valid document of OpenID Connect is at the address",
            Self::IssuerMismatch(_) => "the document is of another issuer",
            Self::AddressRefused => "the address is not https or is refused",
        })
    }
}

impl std::error::Error for NotRecognized {}

/// The three ways that are offered when a provider is not recognized, in their order (IDP-2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherWay {
    /// The bundled provider, recommended.
    Bundled,
    /// Another provider of the customer.
    Modern,
    /// The bridge, with its guide.
    Bridge,
}

impl OtherWay {
    /// Every one, in their order.
    pub const ALL: [Self; 3] = [Self::Bundled, Self::Modern, Self::Bridge];
}

/// The members of the document that `ornis` reads. Every other one is ignored.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Document {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: String,
    response_types_supported: Vec<String>,
    subject_types_supported: Vec<String>,
    id_token_signing_alg_values_supported: Vec<String>,
    end_session_endpoint: Option<String>,
}

/// A provider that speaks OpenID Connect.
#[derive(Clone, Debug)]
pub struct Discovered {
    /// Its issuer, exactly as its document writes it: every module receives this text (IDP-2.2).
    pub issuer: String,
    /// Where the browser of a person goes to sign in.
    pub authorization: String,
    /// Where a code is exchanged.
    pub token: HttpsAddress,
    /// Where its keys are.
    pub keys_at: HttpsAddress,
    /// Where the browser goes to sign out, when it has one.
    pub sign_out: Option<String>,
    /// Its keys.
    pub keys: Keys,
}

impl Document {
    /// The document that `bytes` hold, or `None` when it is not a valid one.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let document: Self = serde_json::from_slice(bytes).ok()?;
        let is_code = |kind: &String| kind == "code";
        let has = !document.subject_types_supported.is_empty()
            && !document.id_token_signing_alg_values_supported.is_empty()
            && document.response_types_supported.iter().any(is_code);
        // An address where a browser goes may have a query (RFC 6749, 3.1), never a fragment.
        let is_page = |address: &String| {
            let plain = address.split('?').next().unwrap_or_default();
            let is_text = address.bytes().all(|byte| byte.is_ascii_graphic() && byte != b'#');
            is_text && HttpsAddress::parse(plain).is_some()
        };
        let are_pages = is_page(&document.authorization_endpoint) && document.end_session_endpoint.iter().all(is_page);
        (has && are_pages).then_some(document)
    }
}

/// Whether `ornis` may connect to `address` for a provider (IDP-2.1): never this computer nor its link, nor an
/// address that is of nobody.
pub fn is_allowed(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => {
            let is_refused = address.is_loopback()
                || address.is_link_local()
                || address.is_unspecified()
                || address.is_multicast()
                || address.is_broadcast();
            // The whole network of the unspecified address is of this computer (RFC 1122, 3.2.1.3).
            !is_refused && address.octets()[0] != 0
        }
        IpAddr::V6(address) => {
            let segments = address.segments();
            // An address of IPv4 inside one of IPv6 that a gateway takes out again (RFC 6052).
            let is_translated = segments[..6] == [0x64, 0xFF9B, 0, 0, 0, 0];
            let [.., high, low] = segments;
            let inside = Ipv4Addr::from(u32::from(high) << 16 | u32::from(low));
            let is_refused = address.is_loopback()
                || address.is_unicast_link_local()
                || address.is_unspecified()
                || address.is_multicast();
            !is_refused && (!is_translated || is_allowed(IpAddr::V4(inside)))
        }
    }
}

/// Reads one address: the document, and then the keys that it names.
type Get<'a> = &'a dyn Fn(&HttpsAddress, &str) -> Result<Answer, NoAnswer>;

/// What `path` of the host of `address` answers, which has to be 200.
fn get(read: Get<'_>, address: &HttpsAddress, path: &str) -> Result<Vec<u8>, NotRecognized> {
    match read(address, path) {
        Ok(Answer { status: 200, body, .. }) => Ok(body),
        Err(NoAnswer::AddressRefused) => Err(NotRecognized::AddressRefused),
        Ok(_) | Err(NoAnswer::Silent | NoAnswer::TooLong) => Err(NotRecognized::NotOidc),
    }
}

fn asked(path: &str) -> Request {
    Request {
        method: "GET".to_owned(),
        target: path.to_owned(),
        ..Request::default()
    }
    .header("accept", "application/json")
}

/// Look at the provider whose address a person wrote as `text`. No credential is sent, no redirect is
/// followed, and nothing but its document and its keys is read (IDP-2.1).
pub fn recognize(provider: &dyn AnyProvider, text: &str) -> Result<Discovered, NotRecognized> {
    let read = |address: &HttpsAddress, path: &str| provider.exchange(address, &is_allowed, &asked(path));
    discover(&read, text)
}

/// The bundled provider, whose issuer is `issuer`, as the console signs persons in with it (IDP-7.1). It is on
/// this computer, and nothing that its document names is anywhere else.
pub fn bundled(provider: &dyn LocalProvider, issuer: &str) -> Result<Discovered, NotRecognized> {
    let own = HttpsAddress::parse(issuer).ok_or(NotRecognized::AddressRefused)?;
    let is_own = |address: &HttpsAddress| (&address.host, address.port) == (&own.host, own.port);
    let read = |address: &HttpsAddress, path: &str| {
        if is_own(address) {
            provider.exchange(&asked(path))
        } else {
            Err(NoAnswer::AddressRefused)
        }
    };
    let found = discover(&read, issuer)?;
    is_own(&found.token).then_some(found).ok_or(NotRecognized::NotOidc)
}

fn discover(read: Get<'_>, text: &str) -> Result<Discovered, NotRecognized> {
    let text = text.trim();
    let address = HttpsAddress::parse(text).ok_or(NotRecognized::AddressRefused)?;
    let base = address.path.strip_suffix('/').unwrap_or(&address.path);
    let bytes = get(read, &address, &format!("{base}{DOCUMENT}"))?;
    let document = Document::read(&bytes).ok_or(NotRecognized::NotOidc)?;
    // Byte for byte, one final `/` apart (IDP-2.2).
    let without_end = |address: &str| address.strip_suffix('/').unwrap_or(address).to_owned();
    if without_end(&document.issuer) != without_end(text) {
        return Err(NotRecognized::IssuerMismatch(document.issuer));
    }
    let endpoint = |address: &str| HttpsAddress::parse(address).ok_or(NotRecognized::NotOidc);
    let (token, keys_at) = (endpoint(&document.token_endpoint)?, endpoint(&document.jwks_uri)?);
    let keys = Keys::read(&get(read, &keys_at, &path_of(&keys_at))?).ok_or(NotRecognized::NotOidc)?;
    Ok(Discovered {
        issuer: document.issuer,
        authorization: document.authorization_endpoint,
        token,
        keys_at,
        sign_out: document.end_session_endpoint,
        keys,
    })
}

/// The path of `address` as a request asks for it.
pub(crate) fn path_of(address: &HttpsAddress) -> String {
    match address.path.as_str() {
        "" => "/".to_owned(),
        path => path.to_owned(),
    }
}

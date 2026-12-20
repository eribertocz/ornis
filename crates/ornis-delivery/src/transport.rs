//! The only outbound connections of `ornis-delivery` (CFG-3 row 2, ENG-1.14): HTTPS requests to
//! the hosts of DLV-14.2, made only by `check --release`.

use std::io::Write;

/// The hosts `ornis-delivery` may connect to: the listing of a release, its download addresses
/// and the two hosts they redirect to (DLV-14.2).
pub const ALLOWED_HOSTS: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// The hosts a download address may redirect to (DLV-14.2).
pub const REDIRECT_HOSTS: [&str; 2] = ["objects.githubusercontent.com", "release-assets.githubusercontent.com"];

/// The host of an HTTPS address, `None` for any other scheme or an address with user
/// information or a port.
pub fn https_host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let valid = !authority.is_empty()
        && authority
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'.' || byte == b'-');
    valid.then_some(authority)
}

/// Whether an address may be requested: HTTPS to one of [`ALLOWED_HOSTS`].
pub fn is_allowed(url: &str) -> bool {
    https_host(url).is_some_and(|host| ALLOWED_HOSTS.contains(&host))
}

/// What a server answered to a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The HTTP status code.
    pub status: u16,
    /// The `Location` header of a redirect.
    pub location: Option<String>,
}

/// Why a request failed before any answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportError {
    /// The address is not one `ornis-delivery` may request.
    NotAllowed,
    /// The connection or the transfer failed.
    Failed,
}

/// Makes one GET request, without following redirects; the body of a `200` answer is written
/// to `body`, and nothing else is.
pub trait Transport {
    /// The answer to a GET request of `url`.
    fn get(&self, url: &str, body: &mut dyn Write) -> Result<Answer, TransportError>;
}

/// The characters of a path segment that need no percent-encoding (RFC 3986, unreserved).
fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

/// A text as one percent-encoded path segment.
pub fn path_segment(text: &str) -> String {
    let mut segment = String::with_capacity(text.len());
    for byte in text.bytes() {
        if is_unreserved(byte) {
            segment.push(char::from(byte));
        } else {
            segment.push_str(&format!("%{byte:02X}"));
        }
    }
    segment
}

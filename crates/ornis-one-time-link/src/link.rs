//! A one-time link and the cookie of the browser that used it: 128 random bits each (IDP-8.1).

use aws_lc_rs::digest::{SHA256, digest};
use ornis_random::{Randomness, RandomnessError};
use serde::{Deserialize, Serialize};
use std::fmt::{self, Write};
use zeroize::Zeroizing;

/// The random bytes of a link and of a cookie.
const BYTES: usize = 16;
/// The hexadecimal digits of them.
const DIGITS: usize = 2 * BYTES;

/// 128 random bits that are shown to one person and kept nowhere: only their [`Digest`] is.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(Zeroizing<String>);

/// A one-time link, without the address of its page.
pub type Link = Token;
/// The cookie of the browser that used a link.
pub type Cookie = Token;

impl Token {
    /// A new one.
    pub fn draw(randomness: &dyn Randomness) -> Result<Self, RandomnessError> {
        let mut bytes = Zeroizing::new([0; BYTES]);
        randomness.fill(bytes.as_mut())?;
        Ok(Self(Zeroizing::new(hexadecimal(bytes.as_ref()))))
    }

    /// The one that `text` writes, or `None` when it is not one.
    pub fn parse(text: &str) -> Option<Self> {
        let is_digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        (text.len() == DIGITS && text.bytes().all(is_digit)).then(|| Self(Zeroizing::new(text.to_owned())))
    }

    /// The text, to be given to the person or to its browser and nowhere else (IDP-8.4).
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The address of the link on the console `console`, `https://<name>:<port>`: the link is in the
    /// fragment, which no server and no log receives (IDP-8.1, IDP-8.5).
    pub fn address(&self, console: &str) -> Zeroizing<String> {
        Zeroizing::new(format!("{console}{LINK_PAGE}#{}", self.expose()))
    }

    /// What is kept of it.
    pub fn digest(&self) -> Digest {
        Digest(hexadecimal(digest(&SHA256, self.0.as_bytes()).as_ref()))
    }
}

/// The path of the page of a link, on the name of the console.
pub const LINK_PAGE: &str = "/link";

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(..)")
    }
}

/// The SHA-256 of a [`Token`], from which nobody makes it again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Digest(String);

fn hexadecimal(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        // Writing to a text never fails.
        let _written = write!(text, "{byte:02x}");
    }
    text
}

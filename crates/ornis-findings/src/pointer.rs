//! A JSON Pointer (RFC 6901) into the release sheet.

use serde::{Serialize, Serializer};

/// A JSON Pointer (RFC 6901), built from its reference tokens so that it is always valid.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JsonPointer(String);

impl JsonPointer {
    /// The pointer to the whole document: the empty string.
    pub fn root() -> Self {
        Self::default()
    }

    /// The pointer made of these reference tokens, each escaped (`~` as `~0`, `/` as `~1`).
    pub fn from_tokens<T: AsRef<str>>(tokens: &[T]) -> Self {
        let mut text = String::new();
        for token in tokens {
            text.push('/');
            text.push_str(&token.as_ref().replace('~', "~0").replace('/', "~1"));
        }
        Self(text)
    }

    /// The pointer as text, for example `/files/0/sha256`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Serialize for JsonPointer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

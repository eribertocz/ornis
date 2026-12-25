//! A text that no log, error or `Debug` form ever shows (ENG-1.15).

use crate::encoding::base64url;
use ornis_random::{Randomness, RandomnessError};
use std::fmt;
use zeroize::Zeroizing;

/// The random bytes of a secret that `ornis` makes.
const BYTES: usize = 32;

/// A secret: a key, a password, a login code or a token. It is wiped when it is dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// The secret `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self(Zeroizing::new(text.into()))
    }

    /// A new secret of 256 random bits.
    pub fn draw(randomness: &dyn Randomness) -> Result<Self, RandomnessError> {
        let mut bytes = Zeroizing::new([0; BYTES]);
        randomness.fill(bytes.as_mut())?;
        Ok(Self::new(base64url(bytes.as_ref())))
    }

    /// The text, to be sent where it belongs or kept in a secret place, and nowhere else.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

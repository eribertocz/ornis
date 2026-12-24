//! The root key sealed to the recovery key (NET-2.9), in the standard form of age: the only copy that stays
//! on the computer and goes into every backup.

#![allow(
    deprecated,
    reason = "BKP-2.2 states the X25519 keys of age, which its library now recommends only for keys that exist"
)]

use crate::{AuthorityError, SecretKey};
use age::x25519::{Identity, Recipient};
use std::fmt;

/// The longest sealed key.
const SEALED_LENGTH: usize = 8192;

/// The public half of the recovery key: a text that begins with `age1`.
#[derive(Clone)]
pub struct RecoveryRecipient(Recipient);

impl RecoveryRecipient {
    /// The recipient `text`.
    pub fn parse(text: &str) -> Result<Self, AuthorityError> {
        text.parse().map(Self).map_err(|_| AuthorityError::RecoveryKey)
    }
}

impl fmt::Debug for RecoveryRecipient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "RecoveryRecipient({})", self.0)
    }
}

/// The recovery key itself, which a person typed. It is never shown nor kept.
pub struct RecoveryKey(Identity);

impl RecoveryKey {
    /// The recovery key `text`.
    pub fn parse(text: &str) -> Result<Self, AuthorityError> {
        text.parse().map(Self).map_err(|_| AuthorityError::RecoveryKey)
    }

    /// Its public half.
    pub fn recipient(&self) -> RecoveryRecipient {
        RecoveryRecipient(self.0.to_public())
    }
}

impl fmt::Debug for RecoveryKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RecoveryKey(..)")
    }
}

/// The root key, encrypted: it says nothing to whoever has no recovery key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedKey(String);

impl SealedKey {
    /// The sealed key `text`, as [`Self::as_str`] gave it. Whether it opens, only the recovery key tells.
    pub fn from_text(text: String) -> Result<Self, AuthorityError> {
        let is_one = text.len() <= SEALED_LENGTH && text.starts_with("-----BEGIN AGE ENCRYPTED FILE-----");
        is_one.then_some(Self(text)).ok_or(AuthorityError::Unreadable)
    }

    /// The text, to be kept and copied.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The key inside, opened with `recovery`.
    pub fn open(&self, recovery: &RecoveryKey) -> Result<SecretKey, AuthorityError> {
        let opened = age::decrypt(&recovery.0, self.0.as_bytes()).map_err(|_| AuthorityError::RecoveryKey)?;
        String::from_utf8(opened)
            .map(SecretKey::new)
            .map_err(|_| AuthorityError::Unreadable)
    }
}

impl SecretKey {
    /// The key encrypted to `recipient` only.
    pub fn seal(&self, recipient: &RecoveryRecipient) -> Result<SealedKey, AuthorityError> {
        let sealed = age::encrypt_and_armor(&recipient.0, self.expose_pem().as_bytes());
        sealed.map(SealedKey).map_err(|_| AuthorityError::Signing)
    }
}

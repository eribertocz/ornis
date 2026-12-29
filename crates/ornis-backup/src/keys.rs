//! The keys of the backups (BKP-2.2, BKP-2.3): the two recipients, both post-quantum, and the one that signs.

use crate::BackupError;
use age::pq;
use age::secrecy::ExposeSecret;
use aws_lc_rs::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use ornis_random::{Randomness, RandomnessError};
use ornis_release_files::Sha256;
use std::fmt;
use zeroize::Zeroizing;

/// The public half of a key that opens backups: a text that begins with `age1pq1`. The library is built without the
/// older kind, which is not even read.
#[derive(Clone)]
pub struct Recipient(pq::Recipient);

impl Recipient {
    /// The recipient `text`.
    pub fn parse(text: &str) -> Result<Self, BackupError> {
        text.parse().map(Self).map_err(|_| BackupError::Key)
    }

    pub(crate) const fn inner(&self) -> &pq::Recipient {
        &self.0
    }
}

impl fmt::Display for Recipient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl fmt::Debug for Recipient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Recipient({})", self.0)
    }
}

/// A kind of key that opens backups. Each is never shown by accident: its text is asked for by name.
macro_rules! identity {
    ($(#[$documentation:meta])* $name:ident) => {
        $(#[$documentation])*
        pub struct $name(pq::Identity);

        impl $name {
            /// A new one. Its randomness is that of the library (ENG-1.7).
            pub fn generate() -> Self {
                Self(pq::Identity::generate())
            }

            /// The key `text`.
            pub fn parse(text: &str) -> Result<Self, BackupError> {
                text.parse().map(Self).map_err(|_| BackupError::Key)
            }

            /// Its text, only for the place that keeps or shows it.
            pub fn expose(&self) -> Zeroizing<String> {
                Zeroizing::new(self.0.to_string().expose_secret().to_owned())
            }

            /// Its public half.
            pub fn recipient(&self) -> Recipient {
                Recipient(self.0.to_public())
            }

            pub(crate) const fn inner(&self) -> &pq::Identity {
                &self.0
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(concat!(stringify!($name), "(..)"))
            }
        }
    };
}

identity! {
    /// The installation key: a secret of the computer, for the tests and the automatic returns.
    InstallationKey
}

identity! {
    /// The recovery key: shown once and kept nowhere, for when the computer is lost.
    RecoveryKey
}

/// The key that signs the manifests, an Ed25519 one.
pub struct SigningKey {
    seed: Zeroizing<[u8; 32]>,
    pair: Ed25519KeyPair,
}

impl SigningKey {
    /// A new one.
    pub fn draw(randomness: &dyn Randomness) -> Result<Self, RandomnessError> {
        let mut seed = Zeroizing::new([0; 32]);
        randomness.fill(seed.as_mut())?;
        Self::of_seed(seed).ok_or(RandomnessError)
    }

    fn of_seed(seed: Zeroizing<[u8; 32]>) -> Option<Self> {
        let pair = Ed25519KeyPair::from_seed_unchecked(seed.as_ref()).ok()?;
        Some(Self { seed, pair })
    }

    /// The key whose [`Self::expose`] is `text`.
    pub fn parse(text: &str) -> Result<Self, BackupError> {
        let digits = text.as_bytes();
        let is_one = digits.len() == 64 && digits.iter().all(u8::is_ascii_hexdigit);
        let mut seed = Zeroizing::new([0; 32]);
        for (byte, pair) in seed.iter_mut().zip(digits.as_chunks::<2>().0) {
            let pair = std::str::from_utf8(pair).map_err(|_| BackupError::Key)?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| BackupError::Key)?;
        }
        Self::of_seed(seed).filter(|_| is_one).ok_or(BackupError::Key)
    }

    /// Its text, only for the place that keeps it: 64 hexadecimal digits.
    pub fn expose(&self) -> Zeroizing<String> {
        let mut text = Zeroizing::new(String::with_capacity(64));
        for byte in self.seed.iter() {
            for half in [byte >> 4, byte & 15] {
                text.push(char::from_digit(half.into(), 16).unwrap_or('0'));
            }
        }
        text
    }

    /// Who signs with it.
    pub fn signer(&self) -> Signer {
        let mut public = [0; 32];
        for (byte, own) in public.iter_mut().zip(self.pair.public_key().as_ref()) {
            *byte = *own;
        }
        Signer(public)
    }

    /// The signature of `bytes`, of 64 bytes.
    pub(crate) fn sign(&self, bytes: &[u8]) -> Vec<u8> {
        self.pair.sign(bytes).as_ref().to_vec()
    }
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SigningKey(..)")
    }
}

/// Who signs: the public half of a [`SigningKey`], 32 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signer([u8; 32]);

impl Signer {
    /// The signer whose [`Self::written`] is `text`.
    pub fn parse(text: &str) -> Result<Self, BackupError> {
        // The 32 bytes have the form of the 32 of a checksum.
        let bytes = Sha256::from_lower_hex(text).ok_or(BackupError::Signature)?;
        let mut public = [0; 32];
        for (byte, pair) in public.iter_mut().zip(bytes.to_hex().as_bytes().as_chunks::<2>().0) {
            let pair = std::str::from_utf8(pair).map_err(|_| BackupError::Signature)?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| BackupError::Signature)?;
        }
        Ok(Self(public))
    }

    /// Its public key: 64 lower-case hexadecimal digits.
    pub fn written(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The SHA-256 of the 32 bytes of the public key: the check code of the sheet (BKP-2.3).
    pub fn fingerprint(&self) -> Sha256 {
        Sha256::of(&self.0)
    }

    /// Whether `signature` is the one of exactly `bytes`.
    pub fn has_signed(&self, bytes: &[u8], signature: &[u8]) -> bool {
        UnparsedPublicKey::new(&ED25519, self.0)
            .verify(bytes, signature)
            .is_ok()
    }
}

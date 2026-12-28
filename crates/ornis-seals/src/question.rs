//! The question to a time-stamping service (RFC 3161, 2.4.1).

use ornis_random::{Randomness, RandomnessError};
use std::fmt;

/// A SHA-256.
pub type Digest = [u8; 32];

/// The bytes of a nonce: what every service takes.
const NONCE: usize = 8;

/// The head of a question: its version, 1, and the algorithm of its digest, SHA-256. The nonce and the wish for the
/// certificates follow the digest.
const HEAD: [u8; 24] = [
    0x30, 0x43, 0x02, 0x01, 0x01, 0x30, 0x31, 0x30, 0x0D, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02,
    0x01, 0x05, 0x00, 0x04, 0x20,
];
/// The head of the nonce, an integer.
const NONCE_HEAD: [u8; 2] = [0x02, 0x08];
/// "Send the certificates": without them nobody could check the answer later without asking somebody.
const WITH_CERTIFICATES: [u8; 3] = [0x01, 0x01, 0xFF];

/// One question: a digest, and a nonce that says which answer is of it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Question {
    digest: Digest,
    nonce: [u8; NONCE],
}

impl fmt::Debug for Question {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Question(..)")
    }
}

impl Question {
    /// The question whose digest is `digest` and whose nonce is `nonce`, a positive integer of eight bytes.
    pub const fn new(digest: Digest, nonce: [u8; NONCE]) -> Self {
        Self { digest, nonce }
    }

    /// A new question about `digest`.
    pub fn draw(digest: Digest, randomness: &dyn Randomness) -> Result<Self, RandomnessError> {
        let mut nonce = [0; NONCE];
        randomness.fill(&mut nonce)?;
        // A positive integer has one form of eight bytes only when its first one is between these two.
        nonce[0] = nonce[0] & 0x7F | 0x40;
        Ok(Self::new(digest, nonce))
    }

    /// The digest that is asked about.
    pub(crate) const fn digest(&self) -> &Digest {
        &self.digest
    }

    /// The nonce, as the content of an integer.
    pub(crate) const fn nonce(&self) -> &[u8] {
        &self.nonce
    }

    /// The question in DER.
    pub fn written(&self) -> Vec<u8> {
        [
            HEAD.as_slice(),
            &self.digest,
            &NONCE_HEAD,
            &self.nonce,
            &WITH_CERTIFICATES,
        ]
        .concat()
    }
}

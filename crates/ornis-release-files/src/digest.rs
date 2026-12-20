//! The SHA-256 of a release file, through the approved TLS crypto library (TEC-1).

use aws_lc_rs::digest;
use std::fmt::Write as _;
use std::io::{self, Read};

/// A SHA-256 digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha256([u8; 32]);

impl Sha256 {
    /// The SHA-256 of some data.
    pub fn of(data: &[u8]) -> Self {
        Self::from_digest(&digest::digest(&digest::SHA256, data))
    }

    /// The SHA-256 of everything a reader gives, read in pieces so that a large file is never
    /// held in memory.
    pub fn of_reader(mut reader: impl Read) -> io::Result<Self> {
        let mut context = digest::Context::new(&digest::SHA256);
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                return Ok(Self::from_digest(&context.finish()));
            }
            context.update(buffer.get(..read).unwrap_or_default());
        }
    }

    /// The digest written as 64 lower-case hexadecimal digits, as DLV-4.1 writes it, or `None`
    /// when the text is not one.
    pub fn from_lower_hex(text: &str) -> Option<Self> {
        let digits = text.as_bytes();
        let lower = |byte: &u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte);
        if digits.len() != 64 || !digits.iter().all(lower) {
            return None;
        }
        let mut bytes = [0_u8; 32];
        let (pairs, _) = digits.as_chunks::<2>();
        for (byte, pair) in bytes.iter_mut().zip(pairs) {
            *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
        }
        Some(Self(bytes))
    }

    /// The digest as 64 lower-case hexadecimal digits.
    pub fn to_hex(&self) -> String {
        self.0.iter().fold(String::with_capacity(64), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
    }

    fn from_digest(digest: &digest::Digest) -> Self {
        let mut bytes = [0_u8; 32];
        bytes.copy_from_slice(digest.as_ref());
        Self(bytes)
    }
}

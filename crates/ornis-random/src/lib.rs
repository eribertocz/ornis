//! The randomness interface of `ornis` (ENG-1.7): the only place that draws random bytes.
//!
//! Every other crate receives a [`Randomness`], so that the same input, clock and randomness
//! give the same output, and tests give the bytes they need.
#![forbid(unsafe_code)]

use std::fmt;
use std::sync::atomic::{AtomicU8, Ordering};

/// The source of randomness gave no bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RandomnessError;

impl fmt::Display for RandomnessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the source of randomness failed")
    }
}

impl std::error::Error for RandomnessError {}

/// A source of random bytes.
pub trait Randomness {
    /// Fill `bytes` with random bytes. When it fails, `bytes` must not be used.
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomnessError>;
}

/// The random generator of the system, through aws-lc-rs.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRandomness;

impl Randomness for SystemRandomness {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomnessError> {
        aws_lc_rs::rand::fill(bytes).map_err(|_| RandomnessError)
    }
}

/// Bytes that count up from a first one, the same in every run, for tests.
#[derive(Debug)]
pub struct CountingRandomness {
    next: AtomicU8,
}

impl CountingRandomness {
    /// A source whose first byte is `first`.
    pub const fn starting_at(first: u8) -> Self {
        Self {
            next: AtomicU8::new(first),
        }
    }
}

impl Randomness for CountingRandomness {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomnessError> {
        for byte in bytes {
            *byte = self.next.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

/// A source that always fails, for tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct FailingRandomness;

impl Randomness for FailingRandomness {
    fn fill(&self, _bytes: &mut [u8]) -> Result<(), RandomnessError> {
        Err(RandomnessError)
    }
}

/// The identifier of a task or a request (ARC-4.1): 128 random bits, written as 32 lower-case
/// hexadecimal digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskIdentifier(u128);

impl TaskIdentifier {
    /// A new identifier drawn from `randomness`.
    pub fn draw(randomness: &dyn Randomness) -> Result<Self, RandomnessError> {
        let mut bytes = [0; 16];
        randomness.fill(&mut bytes)?;
        Ok(Self(u128::from_be_bytes(bytes)))
    }

    /// The identifier `text` writes, or `None` when it is not 32 lower-case hexadecimal digits.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        if text.len() != 32 || !text.bytes().all(digits) {
            return None;
        }
        u128::from_str_radix(text, 16).ok().map(Self)
    }
}

impl fmt::Display for TaskIdentifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:032x}", self.0)
    }
}

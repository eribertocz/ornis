//! The randomness interface of the program (ENG-1.7): the only place that draws random bytes.

/// A source of random bytes.
pub trait Randomness {
    /// Fill `bytes` with random bytes; `false` when the source failed.
    fn fill(&self, bytes: &mut [u8]) -> bool;
}

/// The random generator of the system, through aws-lc-rs.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRandomness;

impl Randomness for SystemRandomness {
    fn fill(&self, bytes: &mut [u8]) -> bool {
        aws_lc_rs::rand::fill(bytes).is_ok()
    }
}

/// The same bytes every time, for tests.
#[derive(Clone, Copy, Debug)]
pub struct FixedRandomness(pub u8);

impl Randomness for FixedRandomness {
    fn fill(&self, bytes: &mut [u8]) -> bool {
        bytes.fill(self.0);
        true
    }
}

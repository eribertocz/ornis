//! The candidates of the bundled provider (PRT-2.2, PRT-3.1).

use std::fmt;

/// A candidate of the bundled provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CandidateName {
    /// Pocket ID.
    PocketId,
    /// Rauthy.
    Rauthy,
}

impl CandidateName {
    /// Every candidate.
    pub const ALL: [Self; 2] = [Self::PocketId, Self::Rauthy];

    /// The candidate named `text` on the command line, `pocket-id` or `rauthy`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|candidate| candidate.as_str() == text)
    }

    /// The name of the candidate, as in the synopsis and the pinned file.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PocketId => "pocket-id",
            Self::Rauthy => "rauthy",
        }
    }

    /// The name of the service of the candidate: `ornis-practical-test-<candidate>` (PRT-2.7).
    pub fn service_name(self) -> String {
        format!("ornis-practical-test-{}", self.as_str())
    }
}

impl fmt::Display for CandidateName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

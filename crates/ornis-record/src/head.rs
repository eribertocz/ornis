//! The head of the record, `record-head.json` (ADM-6.4).

use crate::digest::EntryDigest;
use serde::{Deserialize, Serialize};

/// The number and the digest of the last entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Head {
    /// The version of the document, 1.
    version: Version,
    /// The entries of the record.
    pub entries: u64,
    /// The digest of the last one.
    pub head: EntryDigest,
}

/// The only version of the document so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
struct Version;

impl TryFrom<u32> for Version {
    type Error = &'static str;

    fn try_from(version: u32) -> Result<Self, Self::Error> {
        if version == 1 {
            Ok(Self)
        } else {
            Err("not a known version")
        }
    }
}

impl From<Version> for u32 {
    fn from(_: Version) -> Self {
        1
    }
}

impl Head {
    /// The head of a record without entries.
    pub const EMPTY: Self = Self::new(0, EntryDigest::NONE);

    /// A head that no record has: more entries than any record holds.
    pub const UNREADABLE: Self = Self::new(u64::MAX, EntryDigest::NONE);

    /// The head after entry number `entries`, whose digest is `head`.
    pub const fn new(entries: u64, head: EntryDigest) -> Self {
        Self {
            version: Version,
            entries,
            head,
        }
    }
}

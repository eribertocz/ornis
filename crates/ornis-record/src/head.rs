//! The head of the record, `record-head.json` (ADM-6.4).

use crate::digest::EntryDigest;
use ornis_durable::Version;
use serde::{Deserialize, Serialize};

/// The number and the digest of the last entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Head {
    /// The version of the document, 1.
    version: Version<1>,
    /// The entries of the record.
    pub entries: u64,
    /// The digest of the last one.
    pub head: EntryDigest,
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

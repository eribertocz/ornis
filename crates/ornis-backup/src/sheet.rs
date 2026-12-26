//! The recovery key as a person reads it (BKP-2.2, BKP-2.3): its groups, the one that is asked for, and the code of the
//! sheet.

use crate::{BackupError, RecoveryKey, Signer};
use ornis_random::{Randomness, RandomnessError};
use std::fmt;
use zeroize::Zeroizing;

/// The characters of one group.
const GROUP: usize = 4;
/// The fixed beginning of every post-quantum key of `age`: a group with any of it proves little.
const BEGINNING: &str = "AGE-SECRET-KEY-PQ-1";

/// The recovery key in numbered groups of 4 characters, held only in memory until the person confirmed it.
pub struct RecoveryGroups(Zeroizing<String>);

impl RecoveryGroups {
    /// The groups of the recovery key `text`.
    pub fn of(text: &str) -> Result<Self, BackupError> {
        // Only a whole key is ever shown: one that does not open anything would be found when it is needed.
        RecoveryKey::parse(text).map(|key| Self(key.expose()))
    }

    /// The groups, in order: the first is group 1.
    pub fn groups(&self) -> impl ExactSizeIterator<Item = &str> {
        let text = self.0.as_str();
        // Every character of the key is of one byte.
        (0..text.len().div_ceil(GROUP)).map(move |index| {
            let start = index * GROUP;
            text.get(start..text.len().min(start + GROUP)).unwrap_or_default()
        })
    }

    /// The number of the group to ask for: never one with any of the fixed beginning, nor the last.
    pub fn choose(&self, randomness: &dyn Randomness) -> Result<usize, RandomnessError> {
        let first = BEGINNING.len().div_ceil(GROUP) + 1;
        let count = self.groups().len().saturating_sub(first);
        let count = u64::try_from(count)
            .ok()
            .filter(|count| *count > 0)
            .ok_or(RandomnessError)?;
        let mut bytes = [0; 8];
        randomness.fill(&mut bytes)?;
        // 64 bits for less than 500 groups: no group is noticeably more likely.
        let drawn = usize::try_from(u64::from_be_bytes(bytes) % count).map_err(|_| RandomnessError)?;
        Ok(first + drawn)
    }

    /// Whether `typed` is the group `number`, without its spaces and in any case.
    pub fn is_group(&self, number: usize, typed: &str) -> bool {
        let typed: Zeroizing<String> = Zeroizing::new(typed.split_whitespace().collect());
        let group = number.checked_sub(1).and_then(|index| self.groups().nth(index));
        group.is_some_and(|group| group.eq_ignore_ascii_case(&typed))
    }

    /// The text of the key, only for the sheet.
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RecoveryGroups {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RecoveryGroups(..)")
    }
}

/// The text of the QR code of the sheet, all in the characters of the alphanumeric mode: with the recovery key, or
/// without it for the sheet of a new check code (BKP-2.6).
pub fn sheet_code(key: Option<&RecoveryGroups>, signer: &Signer) -> Zeroizing<String> {
    let key = key.map(RecoveryGroups::text).unwrap_or_default();
    let fingerprint = signer.fingerprint().to_hex().to_uppercase();
    Zeroizing::new(format!("ORNIS1:{key}:{fingerprint}"))
}

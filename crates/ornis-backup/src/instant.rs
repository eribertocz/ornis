//! The instant of a backup, in whole seconds, and the name of its file (BKP-2.1).

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The instant of a backup: the one of everything in it (BKP-1.3), without what is finer than a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BackupInstant(SystemTime);

impl BackupInstant {
    /// The second of `instant`.
    pub fn of(instant: SystemTime) -> Self {
        let seconds = instant.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        Self(UNIX_EPOCH + Duration::from_secs(seconds))
    }

    /// The instant.
    pub const fn time(self) -> SystemTime {
        self.0
    }

    /// The seconds since 1970.
    pub fn seconds(self) -> u64 {
        self.0.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
    }

    /// `2026-12-26T02:30:00Z`: RFC 3339, UTC, seconds.
    pub fn written(self) -> String {
        ornis_clock::instant::written(self.0).replace(".000Z", "Z")
    }

    /// The instant `text` writes, only in the exact form of [`Self::written`].
    pub fn read(text: &str) -> Option<Self> {
        let seconds = text.strip_suffix('Z')?;
        ornis_clock::instant::read(&format!("{seconds}.000Z")).map(Self)
    }

    /// `20261226T023000Z`, as in the name of a file.
    fn compact(self) -> String {
        self.written().replace(['-', ':'], "")
    }
}

impl Serialize for BackupInstant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.written())
    }
}

impl<'de> Deserialize<'de> for BackupInstant {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::read(&text).ok_or_else(|| de::Error::custom("not an instant in seconds"))
    }
}

/// The name of the file of the backup of `instant`.
pub fn backup_name(instant: BackupInstant) -> String {
    format!("ornis-backup-{}.age", instant.compact())
}

/// The name of the archive that a restore makes of the state of `instant` (BKP-5.2).
pub fn archive_name(instant: BackupInstant) -> String {
    format!("ornis-archive-{}.age", instant.compact())
}

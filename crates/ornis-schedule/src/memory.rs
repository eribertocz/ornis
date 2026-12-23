//! What is remembered of the scheduled work: `schedule.json` (PRC-7.4).

use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

/// The file of the schedule.
pub const SCHEDULE_FILE: &str = "schedule.json";

/// A last run further in the future than this comes from a clock that was wrong (PRC-4.1).
const WRONG_FUTURE: Duration = Duration::from_secs(24 * 60 * 60);

/// What is remembered of one piece of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remembered {
    /// The quiet hours up to this instant are settled: run, or told as missed.
    #[serde(with = "ornis_clock::instant")]
    pub settled: SystemTime,
    /// When it last ran.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "optional_instant")]
    pub last_run: Option<SystemTime>,
}

/// An instant that may be absent.
mod optional_instant {
    use serde::{Deserializer, Serializer};
    use std::time::SystemTime;

    pub fn serialize<S: Serializer>(instant: &Option<SystemTime>, serializer: S) -> Result<S::Ok, S::Error> {
        match instant {
            Some(instant) => ornis_clock::instant::serialize(instant, serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<SystemTime>, D::Error> {
        ornis_clock::instant::deserialize(deserializer).map(Some)
    }
}

impl Remembered {
    /// Work that is known since `now` and never ran.
    pub const fn new(now: SystemTime) -> Self {
        Self {
            settled: now,
            last_run: None,
        }
    }

    /// Whether it comes from a clock that was wrong.
    fn is_wrong(&self, now: SystemTime) -> bool {
        let wrong = |instant: SystemTime| instant.duration_since(now).is_ok_and(|ahead| ahead > WRONG_FUTURE);
        wrong(self.settled) || self.last_run.is_some_and(wrong)
    }
}

/// The document of `schedule.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    version: Version<1>,
    work: BTreeMap<String, Remembered>,
    /// The time of the last trusted answer (PRC-4.4).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "optional_instant")]
    trusted: Option<SystemTime>,
}

fn file() -> Result<FileName, DiskError> {
    FileName::new(SCHEDULE_FILE).ok_or(DiskError::Refused)
}

impl Memory {
    /// What the state folder remembers; nothing when it has no such file.
    pub fn read(disk: &dyn Disk) -> Result<Self, DocumentError> {
        Ok(read_document(disk, &file()?)?.unwrap_or_default())
    }

    /// Keep it, durable when it returns.
    pub fn keep(&self, disk: &dyn Disk) -> Result<(), DocumentError> {
        replace_document(disk, &file()?, self)
    }

    /// What is remembered of the work `identifier`. Work never seen, or whose last run is more
    /// than one day in the future, is known since `now`: it runs at the next quiet hour.
    pub fn of(&mut self, identifier: &str, now: SystemTime) -> Remembered {
        let known = self.work.get(identifier).filter(|known| !known.is_wrong(now));
        let remembered = known.copied().unwrap_or(Remembered::new(now));
        self.work.insert(identifier.to_owned(), remembered);
        remembered
    }

    /// The work `identifier` started at `now`: it does not run again on this local date.
    pub fn ran(&mut self, identifier: &str, now: SystemTime) {
        let remembered = Remembered {
            settled: now,
            last_run: Some(now),
        };
        self.work.insert(identifier.to_owned(), remembered);
    }

    /// The missed quiet hours of the work `identifier` up to `now` were told, and it waits.
    pub fn told(&mut self, identifier: &str, now: SystemTime) {
        self.of(identifier, now);
        if let Some(remembered) = self.work.get_mut(identifier) {
            remembered.settled = now;
        }
    }

    /// The time of the last trusted answer.
    pub const fn trusted(&self) -> Option<SystemTime> {
        self.trusted
    }

    /// Remember the time of a trusted answer.
    pub fn trust(&mut self, trusted: SystemTime) {
        self.trusted = Some(trusted);
    }
}

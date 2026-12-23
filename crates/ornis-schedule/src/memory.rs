//! What is remembered of the scheduled work: `schedule.json` (PRC-7.4).

use crate::work::{QuietTime, Work, is_due};
use ornis_clock::{Date, HourOfDay};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

/// The file of the schedule.
pub const SCHEDULE_FILE: &str = "schedule.json";

/// A last run further in the future than this comes from a clock that was wrong (PRC-4.1).
const WRONG_FUTURE: Duration = Duration::from_secs(24 * 60 * 60);

/// When a piece of work last ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LastRun {
    /// The instant.
    #[serde(with = "ornis_clock::instant")]
    pub instant: SystemTime,
    /// The day it was then in the zone of then: a later change of zone does not give that day
    /// again (PRC-4.1).
    pub date: Date,
}

/// What is remembered of one piece of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remembered {
    /// The quiet hours up to this instant are settled: run, or told as missed.
    #[serde(with = "ornis_clock::instant")]
    pub settled: SystemTime,
    /// The quiet hour that counts since then (PRC-4.5).
    pub quiet_hour: HourOfDay,
    /// When it last ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<LastRun>,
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
    /// Work that is known since `now`, with this quiet hour, and never ran.
    pub const fn new(now: SystemTime, quiet_hour: HourOfDay) -> Self {
        Self {
            settled: now,
            quiet_hour,
            last_run: None,
        }
    }

    /// Whether it comes from a clock that was wrong.
    fn is_wrong(&self, now: SystemTime) -> bool {
        let wrong = |instant: SystemTime| instant.duration_since(now).is_ok_and(|ahead| ahead > WRONG_FUTURE);
        wrong(self.settled) || self.last_run.is_some_and(|last| wrong(last.instant))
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

    /// What is remembered of `work`. Work never seen, or whose last run is more than one day in
    /// the future, is known since `now`: it runs at the next quiet hour. So does work whose quiet
    /// hour changed, once nothing that was missed before is left to run or to tell (PRC-4.5).
    pub fn of(&mut self, work: &Work, now: SystemTime, quiet: QuietTime<'_>) -> Remembered {
        let known = self.work.get(work.identifier).filter(|known| !known.is_wrong(now));
        let mut remembered = known.copied().unwrap_or(Remembered::new(now, quiet.hour));
        if remembered.quiet_hour != quiet.hour && !is_due(work, &remembered, now, quiet.zone) {
            remembered.quiet_hour = quiet.hour;
            remembered.settled = now;
        }
        self.work.insert(work.identifier.to_owned(), remembered);
        remembered
    }

    /// `work` started at `now`: it does not run again on this local date.
    pub fn ran(&mut self, work: &Work, now: SystemTime, quiet: QuietTime<'_>) {
        let last_run = LastRun {
            instant: now,
            date: quiet.zone.local(now).0,
        };
        let remembered = Remembered {
            last_run: Some(last_run),
            ..Remembered::new(now, quiet.hour)
        };
        self.work.insert(work.identifier.to_owned(), remembered);
    }

    /// The missed quiet hours of `work` up to `now` were told, and it waits.
    pub fn told(&mut self, work: &Work, now: SystemTime, quiet: QuietTime<'_>) {
        let remembered = Remembered {
            last_run: self.of(work, now, quiet).last_run,
            ..Remembered::new(now, quiet.hour)
        };
        self.work.insert(work.identifier.to_owned(), remembered);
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

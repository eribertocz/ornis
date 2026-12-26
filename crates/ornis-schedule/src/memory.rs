//! What is remembered of the scheduled work: `schedule.json` (PRC-7.4).

use crate::work::{QuietTime, Work, missed_before_a_change};
use ornis_clock::{Date, HourOfDay, Zone};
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remembered {
    /// The quiet hours up to this instant are settled: run, or told as missed.
    #[serde(with = "ornis_clock::instant")]
    pub settled: SystemTime,
    /// The quiet hour that counts since then (PRC-4.5).
    pub quiet_hour: HourOfDay,
    /// Its zone, as [`Zone::identifier`] writes it (PRC-4.6).
    pub zone: String,
    /// The days missed by an earlier quiet hour or zone, which nobody was told yet.
    #[serde(default, skip_serializing_if = "is_none")]
    pub missed: u32,
    /// When it last ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<LastRun>,
    /// From when on it does not wait for its quiet hour, for work that is asked for once and that something ends.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "optional_instant")]
    pub ends: Option<SystemTime>,
}

/// Whether no day was missed: the document leaves it out.
#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde gives the field by reference")]
const fn is_none(days: &u32) -> bool {
    *days == 0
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
    pub fn new(now: SystemTime, quiet: QuietTime<'_>) -> Self {
        Self {
            settled: now,
            quiet_hour: quiet.hour,
            zone: quiet.zone.identifier(now),
            missed: 0,
            last_run: None,
            ends: None,
        }
    }

    /// Whether `quiet` is the hour and the zone that count. A zone without a name is known by its
    /// offset at that time, so that a change of its clock is no change of zone.
    fn counts_by(&self, quiet: QuietTime<'_>) -> bool {
        self.quiet_hour == quiet.hour && self.zone == quiet.zone.identifier(self.settled)
    }

    /// The same work once `quiet` is seen in the place of its hour or its zone: the new one counts
    /// from the next time that it arrives, and what the old one missed is still told (PRC-4.5 to
    /// PRC-4.7).
    fn changed(&self, work: &Work, now: SystemTime, quiet: QuietTime<'_>) -> Self {
        // A zone that this computer no longer knows can only be counted in that of now.
        let zone = Zone::of_identifier(&self.zone).unwrap_or_else(|| quiet.zone.clone());
        let hour = self.quiet_hour;
        let missed = missed_before_a_change(work, self, now, QuietTime { hour, zone: &zone });
        Self {
            missed: self.missed.saturating_add(missed),
            last_run: self.last_run,
            ends: self.ends,
            ..Self::new(now, quiet)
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
    /// hour or zone changed (PRC-4.5, PRC-4.6).
    pub fn of(&mut self, work: &Work, now: SystemTime, quiet: QuietTime<'_>) -> Remembered {
        let remembered = match self.work.get(work.identifier) {
            Some(known) if known.is_wrong(now) => Remembered {
                ends: known.ends,
                ..Remembered::new(now, quiet)
            },
            Some(known) if known.counts_by(quiet) => known.clone(),
            Some(known) => known.changed(work, now, quiet),
            None => Remembered::new(now, quiet),
        };
        self.work.insert(work.identifier.to_owned(), remembered.clone());
        remembered
    }

    /// Ask once for `work`, seen at `now`: at its quiet hour, or before when `ends` comes first. Asked for again, the
    /// earlier instant counts.
    pub fn ask(&mut self, work: &Work, ends: SystemTime, now: SystemTime, quiet: QuietTime<'_>) {
        let known = self.knows(work);
        let remembered = self.of(work, now, quiet);
        let before = remembered.ends.filter(|_| known);
        let ends = Some(before.map_or(ends, |before| before.min(ends)));
        self.work
            .insert(work.identifier.to_owned(), Remembered { ends, ..remembered });
    }

    /// Whether `work` is remembered. Work that is asked for once, such as a restart, is remembered only until it ran.
    pub fn knows(&self, work: &Work) -> bool {
        self.work.contains_key(work.identifier)
    }

    /// Forget `work`, which was asked for once and ran.
    pub fn forget(&mut self, work: &Work) {
        self.work.remove(work.identifier);
    }

    /// `work` started at `now`: it does not run again on this local date.
    pub fn ran(&mut self, work: &Work, now: SystemTime, quiet: QuietTime<'_>) {
        let last_run = LastRun {
            instant: now,
            date: quiet.zone.local(now).0,
        };
        let remembered = Remembered {
            last_run: Some(last_run),
            ..Remembered::new(now, quiet)
        };
        self.work.insert(work.identifier.to_owned(), remembered);
    }

    /// The missed quiet hours of `work` up to `now` were told, and it waits.
    pub fn told(&mut self, work: &Work, now: SystemTime, quiet: QuietTime<'_>) {
        let remembered = Remembered {
            last_run: self.of(work, now, quiet).last_run,
            ..Remembered::new(now, quiet)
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

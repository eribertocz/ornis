//! Which backups are kept (BKP-1.1).

use crate::BackupInstant;
use ornis_clock::{Date, Zone};
use std::collections::{BTreeMap, BTreeSet};

/// How many are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The latest days with a good backup.
    pub daily: usize,
    /// The latest weeks with one, before those days.
    pub weekly: usize,
}

/// A backup, and whether it is good (BKP-1.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Good {
    /// Its instant.
    pub instant: BackupInstant,
    /// Whether every part passed its check.
    pub is_good: bool,
}

/// The Monday of the ISO week of `date`.
fn week_of(date: Date) -> Option<Date> {
    // 5 January 1970 was a Monday.
    let monday = Date::parse("1970-01-05")?;
    Some(date.plus_days(-date.days_since(monday).rem_euclid(7)))
}

/// The backups of `all` to delete once the newest is good, with the days and the weeks of `zone` (PRC-4.3). When the
/// newest is not good, none: neither a good one nor a failed one is deleted before there is a new good one.
pub fn to_delete(all: &[Good], kept: Kept, zone: &Zone) -> Vec<BackupInstant> {
    let mut sorted = all.to_vec();
    sorted.sort_by_key(|backup| backup.instant);
    if !sorted.last().is_some_and(|newest| newest.is_good) {
        return Vec::new();
    }
    let good = || {
        sorted
            .iter()
            .filter(|backup| backup.is_good)
            .map(|backup| backup.instant)
    };
    let day = |instant: BackupInstant| zone.local(instant.time()).0;
    // The later one of a day, and of a week, takes the place of the one before.
    let days: BTreeMap<Date, BackupInstant> = good().map(|instant| (day(instant), instant)).collect();
    let days: Vec<(Date, BackupInstant)> = days.into_iter().rev().take(kept.daily).collect();
    let first_day = days.last().map(|(date, _)| *date);
    let before = good().filter(|instant| first_day.is_none_or(|first| day(*instant) < first));
    let weeks: BTreeMap<Date, BackupInstant> = before
        .filter_map(|instant| Some((week_of(day(instant))?, instant)))
        .collect();
    let weeks = weeks.into_values().rev().take(kept.weekly);
    let stay: BTreeSet<BackupInstant> = days.into_iter().map(|(_, instant)| instant).chain(weeks).collect();
    let all = sorted.into_iter().map(|backup| backup.instant);
    all.filter(|instant| !stay.contains(instant)).collect()
}

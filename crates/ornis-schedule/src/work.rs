//! Whether a piece of scheduled work runs now, waits or was missed.

use crate::memory::Remembered;
use ornis_clock::{Date, HourOfDay, Zone};
use std::time::{Duration, SystemTime};

/// How late work may start by itself: 15 minutes after its hour (PRC-4.1).
pub const LATEST_START: Duration = Duration::from_secs(15 * 60);

/// How often to decide again while waiting: the clock, the zone and the sleep of the computer may
/// change what is due, so a wait is never one long sleep until the hour.
pub const ASK_AGAIN: Duration = Duration::from_secs(60);

/// A piece of scheduled work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    /// Its identifier, such as `backup`: stable, because `schedule.json` names it.
    pub identifier: &'static str,
    /// Whether it pauses anyone: such work never runs by day (PRC-4.2).
    pub pauses: bool,
    /// The days from one run to the next: 1 for every day.
    pub every_days: u16,
}

/// The quiet hour the administrator chose, in the zone of the computer.
#[derive(Clone, Copy, Debug)]
pub struct QuietTime<'zone> {
    /// The hour.
    pub hour: HourOfDay,
    /// The zone now.
    pub zone: &'zone Zone,
}

impl QuietTime<'_> {
    fn on(&self, date: Date) -> SystemTime {
        self.zone.instant(date, self.hour)
    }

    /// The first day whose quiet hour is after `instant`.
    fn first_after(&self, instant: SystemTime) -> Date {
        let date = self.zone.local(instant).0;
        if self.on(date) > instant {
            date
        } else {
            date.plus_days(1)
        }
    }
}

/// What to do with a piece of work now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Run it now.
    Run {
        /// The days on which it was missed and nobody was told: more than 0 only for work that
        /// pauses, whose notice counts them.
        missed_days: u32,
    },
    /// Do not run it now.
    Wait {
        /// Its next quiet hour.
        until: SystemTime,
        /// The days on which it was missed and nobody was told (PRC-4.2).
        missed_days: u32,
    },
}

/// The first day from which `work` may run, when its next quiet hour is that of `date`: not twice
/// on one local date, and not before its days passed.
fn not_before(work: &Work, remembered: &Remembered, date: Date) -> Date {
    let every = i32::from(work.every_days.max(1));
    let last_run = remembered.last_run.map(|last| last.date);
    last_run.map_or(date, |last| date.max(last.plus_days(every)))
}

/// The first and the last day whose `quiet` hour came by `now` and is not settled; `None` when there
/// is none.
fn due(work: &Work, remembered: &Remembered, now: SystemTime, quiet: QuietTime<'_>) -> Option<(Date, Date)> {
    let first = not_before(work, remembered, quiet.first_after(remembered.settled));
    let latest = quiet.first_after(now).plus_days(-1);
    (first <= latest).then_some((first, latest))
}

/// Whether work of the `quiet` hour of `date` may still start at `now` (PRC-4.1).
fn may_start(date: Date, now: SystemTime, quiet: QuietTime<'_>) -> bool {
    let late = now.duration_since(quiet.on(date));
    late.is_ok_and(|late| late <= LATEST_START)
}

/// The days from `first` to `last`, both counted.
fn days(first: Date, last: Date) -> u32 {
    u32::try_from(last.days_since(first) + 1).unwrap_or(0)
}

/// The days that `work` missed by the `old` hour and zone when another is seen first at `now`: those
/// whose 15 minutes had ended. Work that might still start is work of the new hour (PRC-4.7).
pub(crate) fn missed_before_a_change(work: &Work, remembered: &Remembered, now: SystemTime, old: QuietTime<'_>) -> u32 {
    due(work, remembered, now, old).map_or(0, |(first, latest)| {
        let still = i32::from(may_start(latest, now, old));
        days(first, latest.plus_days(-still))
    })
}

/// Decide about `work` at `now`, from what [`Memory::of`](crate::Memory::of) remembers of it with the
/// same `quiet` hour.
pub fn decide(work: &Work, remembered: &Remembered, now: SystemTime, quiet: QuietTime<'_>) -> Decision {
    let next = quiet.first_after(now.max(remembered.settled));
    let until = quiet.on(not_before(work, remembered, next));
    let (missed_days, in_time) = match due(work, remembered, now, quiet) {
        None => (remembered.missed, false),
        Some((first, latest)) => {
            let in_time = may_start(latest, now, quiet);
            let missed = days(first, latest) - u32::from(in_time);
            (remembered.missed.saturating_add(missed), in_time)
        }
    };
    let today = quiet.zone.local(now).0;
    // Work that pauses nobody runs late too, but never twice on one date.
    let late = !work.pauses && missed_days > 0 && not_before(work, remembered, today) <= today;
    match (work.pauses, in_time || late) {
        (true, true) => Decision::Run { missed_days },
        (true, false) => Decision::Wait { until, missed_days },
        (false, true) => Decision::Run { missed_days: 0 },
        (false, false) => Decision::Wait { until, missed_days: 0 },
    }
}

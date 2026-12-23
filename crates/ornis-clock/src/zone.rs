//! The time zone of the computer (PRC-4.1, PRC-4.3): the only place that names the library of
//! time zones (TEC-1).

use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Timestamp, civil};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::SystemTime;

/// A day of the calendar, which a document writes `2026-12-23`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Date(civil::Date);

impl Date {
    /// The day `day` of `month` of `year`, or `None` when the calendar has no such day.
    pub fn new(year: i16, month: i8, day: i8) -> Option<Self> {
        civil::Date::new(year, month, day).ok().map(Self)
    }

    /// The day written `2026-12-23`, or `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let date = Self(text.parse().ok()?);
        (date.to_string() == text).then_some(date)
    }

    /// The day `days` later, or earlier when negative; the last of the calendar beyond its end.
    pub fn plus_days(self, days: i32) -> Self {
        Self(self.0.saturating_add(jiff::Span::new().days(days)))
    }

    /// The days from `earlier` to this one; negative when this one comes first.
    pub fn days_since(self, earlier: Self) -> i32 {
        let span = earlier.0.until((jiff::Unit::Day, self.0));
        span.map_or(0, |span| span.get_days())
    }
}

impl fmt::Display for Date {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl TryFrom<String> for Date {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or("not a day")
    }
}

impl From<Date> for String {
    fn from(date: Date) -> Self {
        date.to_string()
    }
}

/// An hour of the day, to the minute, which a document writes `HH:MM`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct HourOfDay {
    hour: i8,
    minute: i8,
}

impl HourOfDay {
    /// 00:00.
    pub const MIDNIGHT: Self = Self { hour: 0, minute: 0 };

    /// The hour `hour`:`minute`, or `None` outside 00:00 to 23:59.
    pub const fn new(hour: i8, minute: i8) -> Option<Self> {
        if hour < 0 || hour > 23 || minute < 0 || minute > 59 {
            return None;
        }
        Some(Self { hour, minute })
    }

    /// The hour written `HH:MM`, or `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let (hour, minute) = text.split_once(':')?;
        let number = |part: &str| {
            let digits = part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| part.parse::<i8>().ok()).flatten()
        };
        Self::new(number(hour)?, number(minute)?)
    }
}

impl fmt::Display for HourOfDay {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:02}:{:02}", self.hour, self.minute)
    }
}

impl TryFrom<String> for HourOfDay {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or("not an hour of the day")
    }
}

impl From<HourOfDay> for String {
    fn from(hour: HourOfDay) -> Self {
        hour.to_string()
    }
}

/// A time zone: its name and its rules of the clock change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone(TimeZone);

impl Zone {
    /// Coordinated Universal Time, the zone when that of the computer cannot be read (PRC-4.3).
    pub const fn utc() -> Self {
        Self(TimeZone::UTC)
    }

    /// The zone of an IANA name such as `America/Bogota`, or `None` when the system has none.
    pub fn named(name: &str) -> Option<Self> {
        TimeZone::get(name).ok().map(Self)
    }

    /// The zone that `variable`, a value of `TZ`, gives, or `None` when it cannot be read.
    pub fn of_variable(variable: &str) -> Option<Self> {
        TimeZone::try_system_with_tz_env(Some(variable.as_bytes()))
            .ok()
            .map(Self)
    }

    /// The IANA name, or `None` when the computer gives only the rules of its zone.
    pub fn name(&self) -> Option<&str> {
        self.0.iana_name()
    }

    /// The day and the hour of `instant` in this zone.
    pub fn local(&self, instant: SystemTime) -> (Date, HourOfDay) {
        let local = self.0.to_datetime(timestamp(instant));
        let hour = HourOfDay {
            hour: local.hour(),
            minute: local.minute(),
        };
        (Date(local.date()), hour)
    }

    /// The seconds east of Greenwich of this zone at `instant`.
    fn offset_seconds(&self, instant: SystemTime) -> i32 {
        self.0.to_offset(timestamp(instant)).seconds()
    }

    /// `instant` as a person reads it (PRC-4.3): `2026-12-23 02:30 (America/Bogota)`, with the
    /// offset, `(UTC-05:00)`, when the zone has no name.
    pub fn written(&self, instant: SystemTime) -> String {
        let (date, hour) = self.local(instant);
        format!("{date} {hour} ({})", self.identifier(instant))
    }

    /// The text that a document keeps of this zone: its IANA name, or its offset at `instant`,
    /// `UTC-05:00`, when it has none.
    pub fn identifier(&self, instant: SystemTime) -> String {
        self.name().map_or_else(|| self.offset_written(instant), str::to_owned)
    }

    /// The zone of an [`identifier`](Self::identifier), or `None` when this computer does not know
    /// it.
    pub fn of_identifier(text: &str) -> Option<Self> {
        let offset = text.strip_prefix("UTC").filter(|offset| !offset.is_empty());
        let Some(offset) = offset else {
            return Self::named(text);
        };
        let (digits, sign) = match (offset.strip_prefix('-'), offset.strip_prefix('+')) {
            (Some(digits), _) => (digits, -1),
            (None, digits) => (digits?, 1),
        };
        let hour = HourOfDay::parse(digits)?;
        let minutes = i32::from(hour.hour) * 60 + i32::from(hour.minute);
        let offset = jiff::tz::Offset::from_seconds(sign * minutes * 60).ok()?;
        Some(Self(TimeZone::fixed(offset)))
    }

    fn offset_written(&self, instant: SystemTime) -> String {
        let minutes = self.offset_seconds(instant) / 60;
        let sign = if minutes < 0 { '-' } else { '+' };
        format!("UTC{sign}{:02}:{:02}", minutes.abs() / 60, minutes.abs() % 60)
    }

    /// The instant of `hour` on `date` (PRC-4.1): when the clock change skips that hour, the
    /// change itself, the first minute after it; when it repeats the hour, the first of the two.
    pub fn instant(&self, date: Date, hour: HourOfDay) -> SystemTime {
        let local = date.0.at(hour.hour, hour.minute, 0, 0);
        let ambiguous = self.0.to_ambiguous_timestamp(local);
        let skipped = matches!(ambiguous.offset(), AmbiguousOffset::Gap { .. });
        // In a gap, the later reading is after the change: the change is the last before it.
        let found = if skipped {
            ambiguous.later()
        } else {
            ambiguous.earlier()
        };
        let instant = found.unwrap_or(Timestamp::MAX);
        // The first hour skipped reads as the change itself, which `preceding` would leave out.
        let just_after = instant
            .saturating_add(jiff::SignedDuration::from_nanos(1))
            .unwrap_or(instant);
        let change = skipped.then(|| self.0.preceding(just_after).next()).flatten();
        system_time(change.map_or(instant, |change| change.timestamp()))
    }
}

/// The instant as the library of time zones holds it; the nearest it can hold outside its range.
pub(crate) fn timestamp(instant: SystemTime) -> Timestamp {
    Timestamp::try_from(instant).unwrap_or(if instant < SystemTime::UNIX_EPOCH {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    })
}

/// The time of the system clock that `timestamp` is; every time of the library is one.
pub(crate) fn system_time(timestamp: Timestamp) -> SystemTime {
    SystemTime::try_from(timestamp).unwrap_or(SystemTime::UNIX_EPOCH)
}

/// Where the time zone comes from, read again at each use (PRC-4.3).
pub trait ZoneSource {
    /// The zone now; UTC when it cannot be read.
    fn zone(&self) -> Zone;
}

/// The time zone of the computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemZone;

impl ZoneSource for SystemZone {
    fn zone(&self) -> Zone {
        // Reading with the variable given skips the memory the library keeps for five minutes.
        let variable = std::env::var_os("TZ");
        let variable = variable.as_ref().map(|value| value.as_encoded_bytes());
        TimeZone::try_system_with_tz_env(variable).map_or_else(|_| Zone::utc(), Zone)
    }
}

/// A zone that never changes, for tests.
#[derive(Clone, Debug)]
pub struct FixedZone(pub Zone);

impl ZoneSource for FixedZone {
    fn zone(&self) -> Zone {
        self.0.clone()
    }
}

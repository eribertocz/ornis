//! How long an authority asks to wait: the header `Retry-After` (RFC 9110, 10.2.3), a number of seconds or a date.

use std::time::{Duration, SystemTime};

/// The longest that an authority is obeyed: a certificate that nobody can renew has ended long before.
pub const LONGEST_WAIT: Duration = Duration::from_secs(90 * 24 * 60 * 60);

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The seconds from 1970 to the first moment of a day, by the count of days of the civil calendar; `day` is 1 or more.
fn seconds_of(year: u64, month: u64, day: u64) -> Option<u64> {
    // The year begins in March, so that the day of a leap year is the last one.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year.checked_sub(1)?, month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    days.checked_sub(719_468)?.checked_mul(86_400)
}

/// The instant that `text` writes as `Sun, 06 Nov 1994 08:49:37 GMT`, the one form of a date that is still sent.
fn date(text: &str) -> Option<SystemTime> {
    let (_, rest) = text.split_once(", ")?;
    let parts: Vec<&str> = rest.split(' ').collect();
    let [day, month, year, time, "GMT"] = parts.as_slice() else {
        return None;
    };
    let number = |text: &str, length: usize| -> Option<u64> {
        (text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit())).then(|| text.parse().ok())?
    };
    let month = MONTHS.iter().position(|known| known == month)? as u64 + 1;
    let time: Vec<&str> = time.split(':').collect();
    let [hour, minute, second] = time.as_slice() else {
        return None;
    };
    let (day, hour, minute, second) = (
        number(day, 2)?,
        number(hour, 2)?,
        number(minute, 2)?,
        number(second, 2)?,
    );
    if !(1..=31).contains(&day) || hour >= 24 || minute >= 60 || second > 60 {
        return None;
    }
    let seconds = seconds_of(number(year, 4)?, month, day)? + hour * 3600 + minute * 60 + second;
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

/// The instant until which `text`, a value of `Retry-After` that arrived at `now`, asks to wait; `None` when it is not
/// one. It is never before `now`, nor more than [`LONGEST_WAIT`] after it.
pub fn wait_until(text: &str, now: SystemTime) -> Option<SystemTime> {
    let text = text.trim();
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if is_number {
        // More digits than a number has is only a long wait.
        let seconds = text.parse().unwrap_or(u64::MAX);
        return Some(now + Duration::from_secs(seconds).min(LONGEST_WAIT));
    }
    let left = date(text)?.duration_since(now).unwrap_or_default();
    Some(now + left.min(LONGEST_WAIT))
}

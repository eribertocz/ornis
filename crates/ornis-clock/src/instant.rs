//! The one written form of an instant: RFC 3339, UTC, milliseconds.

use crate::zone::{system_time, timestamp};
use std::time::SystemTime;

/// `instant` in RFC 3339, UTC, with milliseconds, for example `2026-12-23T02:30:00.000Z`. What
/// is finer than a millisecond is cut, never rounded up to a time that has not come.
pub fn written(instant: SystemTime) -> String {
    let milliseconds = timestamp(instant).as_nanosecond().div_euclid(1_000_000);
    let cut = i64::try_from(milliseconds).ok();
    let cut = cut.and_then(|value| jiff::Timestamp::from_millisecond(value).ok());
    format!("{:.3}", cut.unwrap_or(jiff::Timestamp::MIN))
}

/// The instant `text` writes, only in the exact form of [`written`].
pub fn read(text: &str) -> Option<SystemTime> {
    const FORM: &[u8; 24] = b"0000-00-00T00:00:00.000Z";
    let fits = |(byte, form): (u8, &u8)| {
        if *form == b'0' {
            byte.is_ascii_digit()
        } else {
            byte == *form
        }
    };
    // The second 60 is that of a leap second, which no clock of a computer gives.
    if text.len() != FORM.len() || !text.bytes().zip(FORM).all(fits) || text.as_bytes()[17] > b'5' {
        return None;
    }
    Some(system_time(text.parse().ok()?))
}

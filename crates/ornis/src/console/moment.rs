//! An instant as the document writes it (`Moment`): in the local time of this computer, which the browser shows as it comes
//! (PRC-4.3).

use ornis_clock::Zone;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MINUTE: u64 = 60;

/// `instant` in `zone`, RFC 3339 with seconds and the offset of that moment.
pub fn moment(instant: SystemTime, zone: &Zone) -> String {
    let since = instant.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs();
    let (date, hour) = zone.local(instant);
    // The offset is what separates the wall of this zone from that of Greenwich, read as if it were there.
    let wall = Zone::utc().instant(date, hour);
    let wall = wall.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs();
    let of_the_minute = since - since % MINUTE;
    let (sign, offset) = if wall < of_the_minute {
        ('-', of_the_minute - wall)
    } else {
        ('+', wall - of_the_minute)
    };
    let (hours, minutes, seconds) = (offset / 3600, offset / MINUTE % MINUTE, since % MINUTE);
    format!("{date}T{hour}:{seconds:02}{sign}{hours:02}:{minutes:02}")
}

/// `Clock` of the document.
pub fn clock(now: SystemTime, zone: &Zone) -> Value {
    json!({ "now": moment(now, zone), "zone": zone.identifier(now) })
}

#[cfg(test)]
mod tests {
    use super::{clock, moment};
    use ornis_clock::Zone;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn prc_4_3_an_instant_is_written_in_the_time_of_this_computer() {
        let instant = UNIX_EPOCH + Duration::from_secs(1_798_270_207);
        for (zone, written) in [
            ("America/Bogota", "2026-12-26T02:30:07-05:00"),
            ("Asia/Kathmandu", "2026-12-26T13:15:07+05:45"),
            ("America/St_Johns", "2026-12-26T04:00:07-03:30"),
            ("UTC", "2026-12-26T07:30:07+00:00"),
        ] {
            assert_eq!(
                Zone::named(zone).map(|zone| moment(instant, &zone)).as_deref(),
                Some(written),
                "{zone}"
            );
        }
        let without_a_name = Zone::of_identifier("UTC-05:00").map(|zone| clock(instant, &zone)["zone"].clone());
        assert_eq!(without_a_name, Some("UTC-05:00".into()));
    }
}

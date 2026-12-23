//! The time zone of the computer and both days of the clock change (PRC-4.1, PRC-4.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::{Date, FixedZone, HourOfDay, SystemZone, Zone, ZoneSource, instant};
use std::process::Command;
use std::time::Duration;

fn zone(name: &str) -> Zone {
    Zone::named(name).expect("the zone exists")
}

fn at(zone: &Zone, date: &str, hour: &str) -> String {
    let date = Date::parse(date).expect("a date");
    let hour = HourOfDay::parse(hour).expect("an hour");
    instant::written(zone.instant(date, hour))
}

#[test]
fn prc_4_1_an_ordinary_hour_is_that_of_the_zone() {
    assert_eq!(
        at(&zone("America/Bogota"), "2026-12-23", "02:30"),
        "2026-12-23T07:30:00.000Z"
    );
    assert_eq!(
        at(&zone("Asia/Kathmandu"), "2026-12-23", "02:30"),
        "2026-12-22T20:45:00.000Z"
    );
}

#[test]
fn prc_4_1_a_skipped_hour_is_the_first_minute_after_the_change() {
    let madrid = zone("Europe/Madrid");
    for hour in ["02:00", "02:30", "02:59", "03:00"] {
        assert_eq!(at(&madrid, "2027-03-28", hour), "2027-03-28T01:00:00.000Z", "{hour}");
    }
    assert_eq!(
        at(&zone("America/New_York"), "2027-03-14", "02:30"),
        "2027-03-14T07:00:00.000Z"
    );
    // Half an hour skipped, and a change at midnight.
    assert_eq!(
        at(&zone("Australia/Lord_Howe"), "2027-10-03", "02:15"),
        "2027-10-02T15:30:00.000Z"
    );
    assert_eq!(
        at(&zone("Africa/Cairo"), "2027-04-30", "00:30"),
        "2027-04-29T22:00:00.000Z"
    );
}

#[test]
fn prc_4_1_a_repeated_hour_is_the_first_of_the_two() {
    assert_eq!(
        at(&zone("Europe/Madrid"), "2026-10-25", "02:30"),
        "2026-10-25T00:30:00.000Z"
    );
    assert_eq!(
        at(&zone("America/New_York"), "2026-11-01", "01:30"),
        "2026-11-01T05:30:00.000Z"
    );
}

#[test]
fn prc_4_1_an_hour_is_written_with_four_digits_only() {
    for text in ["2:30", "02:3", "24:00", "02:60", "+2:30", "02:30:00", "0230", ""] {
        assert_eq!(HourOfDay::parse(text), None, "{text}");
    }
    assert_eq!(HourOfDay::parse("02:30").expect("an hour").to_string(), "02:30");
}

#[test]
fn prc_4_1_days_are_counted_on_the_calendar() {
    let date = |text| Date::parse(text).expect("a date");
    assert_eq!(date("2026-12-31").plus_days(1), date("2027-01-01"));
    assert_eq!(date("2027-03-01").days_since(date("2027-02-27")), 2);
    assert_eq!(date("2027-02-27").days_since(date("2027-03-01")), -2);
    assert_eq!(Date::parse("2027-2-27"), None);
    assert_eq!(Date::new(2027, 2, 29), None);
}

#[test]
fn prc_4_3_a_zone_gives_its_name_and_the_local_time() {
    let bogota = FixedZone(zone("America/Bogota")).zone();
    assert_eq!(bogota.name(), Some("America/Bogota"));
    let (date, hour) = bogota.local(instant::read("2026-12-23T03:05:59.999Z").expect("an instant"));
    assert_eq!(
        (date.to_string(), hour.to_string()),
        ("2026-12-22".into(), "22:05".into())
    );
    assert_eq!(Zone::utc().name(), Some("UTC"));
    assert_eq!(Zone::named("Nowhere/Invented"), None);
}

#[test]
fn prc_4_3_a_time_is_written_with_its_zone_or_its_offset() {
    let instant = instant::read("2026-12-23T07:30:00.000Z").expect("an instant");
    let of = |variable| Zone::of_variable(variable).expect("a zone").written(instant);
    assert_eq!(of("America/Bogota"), "2026-12-23 02:30 (America/Bogota)");
    assert_eq!(of("COT5"), "2026-12-23 02:30 (UTC-05:00)");
    assert_eq!(of("XYZ-5:45"), "2026-12-23 13:15 (UTC+05:45)");
    assert_eq!(Zone::utc().written(instant), "2026-12-23 07:30 (UTC)");
}

/// Run only the test `prints_the_zone` of this program with `TZ` set to `variable`.
fn zone_of_a_process(variable: &str) -> String {
    let output = Command::new(std::env::current_exe().expect("this program"))
        .args(["--exact", "prints_the_zone", "--nocapture", "--test-threads=1"])
        .env("TZ", variable)
        .output()
        .expect("this program runs");
    let text = String::from_utf8(output.stdout).expect("text");
    let line = text.lines().find_map(|line| line.split_once("zone=<"));
    line.and_then(|(_, rest)| rest.split_once('>'))
        .expect("the zone is printed")
        .0
        .to_owned()
}

#[test]
fn prints_the_zone() {
    use std::io::Write;
    let zone = SystemZone.zone();
    writeln!(std::io::stdout(), "\nzone=<{}>", zone.name().unwrap_or("-")).expect("it prints");
}

#[test]
fn prc_4_3_the_zone_is_that_of_the_computer_and_utc_when_it_cannot_be_read() {
    assert_eq!(zone_of_a_process("Asia/Kathmandu"), "Asia/Kathmandu");
    assert_eq!(zone_of_a_process("Nowhere/Invented"), "UTC");
}

#[test]
fn adm_6_2_an_instant_is_written_in_utc_with_milliseconds() {
    let written = "2026-12-23T07:30:00.120Z";
    let read = instant::read(written).expect("an instant");
    assert_eq!(instant::written(read), written);
    assert_eq!(instant::written(read + Duration::from_nanos(999_999)), written);
    for text in [
        "2026-12-23T07:30:00Z",
        "2026-12-23T07:30:00.120+00:00",
        "2026-12-23 07:30:00.120Z",
        "2026-12-23T07:30:60.120Z",
        "2026-02-30T07:30:00.120Z",
        "x",
    ] {
        assert_eq!(instant::read(text), None, "{text}");
    }
}

#[test]
fn prc_4_6_a_zone_is_read_again_from_the_text_that_a_document_keeps() {
    let noon = instant::read("2027-07-10T12:00:00.000Z").expect("an instant");
    for (variable, identifier) in [
        ("America/Bogota", "America/Bogota"),
        ("<-05>5", "UTC-05:00"),
        ("<+0530>-5:30", "UTC+05:30"),
        ("UTC", "UTC"),
    ] {
        let zone = Zone::of_variable(variable).expect("a zone");
        assert_eq!(zone.identifier(noon), identifier);
        let again = Zone::of_identifier(identifier).expect("a zone");
        assert_eq!(again.local(noon), zone.local(noon), "{identifier}");
    }
    for unknown in ["Nowhere/Invented", "UTC05:00", "UTC+5", "UTC+99:00", "UTC-"] {
        assert!(Zone::of_identifier(unknown).is_none(), "{unknown}");
    }
}

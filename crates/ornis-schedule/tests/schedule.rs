//! When scheduled work runs (PRC-4.1, PRC-4.2) and the clock that moves (PRC-4.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::{Clock, FixedClock, HourOfDay, ManualClock, Zone, instant};
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_schedule::{ClockCheck, ClockWatch, Decision, Memory, QuietTime, SCHEDULE_FILE, Work, decide};
use std::time::{Duration, SystemTime};

const BACKUP: Work = Work {
    identifier: "backup",
    pauses: true,
    every_days: 1,
};
const RENEWAL: Work = Work {
    identifier: "renewal",
    pauses: false,
    every_days: 1,
};
const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(3_600);
const DAY: Duration = Duration::from_secs(24 * 3_600);

fn at(text: &str) -> SystemTime {
    instant::read(&format!("{text}:00.000Z")).expect("an instant")
}

/// A program that asks every minute, as `ornis` does, and what it did.
struct Computer {
    zone: Zone,
    hour: &'static str,
    memory: Memory,
    runs: Vec<SystemTime>,
    missed: Vec<u32>,
}

impl Computer {
    fn new(zone: &str) -> Self {
        Self {
            zone: Zone::named(zone).expect("a zone"),
            hour: "02:30",
            memory: Memory::default(),
            runs: Vec::new(),
            missed: Vec::new(),
        }
    }

    fn quiet<'zone>(&self, zone: &'zone Zone) -> QuietTime<'zone> {
        let hour = HourOfDay::parse(self.hour).expect("an hour");
        QuietTime { hour, zone }
    }

    fn decide(&mut self, work: &Work, now: SystemTime) -> Decision {
        let zone = self.zone.clone();
        let quiet = self.quiet(&zone);
        decide(work, &self.memory.of(work, now, quiet), now, quiet)
    }

    fn ask(&mut self, work: &Work, now: SystemTime) {
        let zone = self.zone.clone();
        let quiet = self.quiet(&zone);
        let (Decision::Run { missed_days } | Decision::Wait { missed_days, .. }) = self.decide(work, now);
        if matches!(self.decide(work, now), Decision::Run { .. }) {
            self.runs.push(now);
            self.memory.ran(work, now, quiet);
        }
        if missed_days > 0 {
            self.missed.push(missed_days);
            self.memory.told(work, now, quiet);
        }
    }

    /// The computer is on from `start` until `end`.
    fn on(&mut self, work: &Work, start: SystemTime, end: SystemTime) {
        let mut now = start;
        while now < end {
            self.ask(work, now);
            now += MINUTE;
        }
    }
}

#[test]
fn prc_4_1_work_runs_once_a_day_at_the_quiet_hour() {
    for work in [BACKUP, RENEWAL] {
        let mut computer = Computer::new("Europe/Madrid");
        computer.on(&work, at("2027-01-10T01:00"), at("2027-01-13T01:00"));
        assert_eq!(
            computer.runs,
            [at("2027-01-10T01:30"), at("2027-01-11T01:30"), at("2027-01-12T01:30")]
        );
        assert_eq!(computer.missed, [0; 0]);
    }
}

#[test]
fn prc_4_1_case_6_on_the_days_of_the_clock_change_it_runs_once() {
    let mut computer = Computer::new("Europe/Madrid");
    computer.on(&BACKUP, at("2027-03-27T12:00"), at("2027-03-29T12:00"));
    assert_eq!(computer.runs, [at("2027-03-28T01:00"), at("2027-03-29T00:30")]);
    let mut computer = Computer::new("Europe/Madrid");
    computer.on(&BACKUP, at("2026-10-24T12:00"), at("2026-10-26T12:00"));
    assert_eq!(computer.runs, [at("2026-10-25T00:30"), at("2026-10-26T01:30")]);
}

#[test]
fn prc_4_1_case_7b_work_starts_up_to_15_minutes_late() {
    for (minutes, runs) in [(0, true), (14, true), (15, true), (16, false)] {
        let mut computer = Computer::new("UTC");
        computer.on(&BACKUP, at("2027-01-10T12:00"), at("2027-01-10T13:00"));
        let start = at("2027-01-11T02:30") + MINUTE * minutes;
        computer.on(&BACKUP, start, start + HOUR);
        assert_eq!(computer.runs, if runs { vec![start] } else { vec![] }, "{minutes}");
        assert_eq!(computer.missed, if runs { vec![] } else { vec![1] }, "{minutes}");
    }
}

#[test]
fn prc_4_2_case_7_a_missed_backup_runs_at_the_next_quiet_hour_and_is_told_once() {
    let mut computer = Computer::new("UTC");
    computer.on(&BACKUP, at("2027-01-10T12:00"), at("2027-01-10T13:00"));
    let start = at("2027-01-11T09:00");
    let next = at("2027-01-12T02:30");
    assert_eq!(
        computer.decide(&BACKUP, start),
        Decision::Wait {
            until: next,
            missed_days: 1
        }
    );
    computer.on(&BACKUP, start, at("2027-01-12T12:00"));
    assert_eq!((computer.runs, computer.missed), (vec![next], vec![1]));
}

#[test]
fn prc_4_2_case_7d_off_for_three_days() {
    let start = at("2027-01-13T09:00");
    for (work, runs, missed) in [(BACKUP, vec![], vec![3]), (RENEWAL, vec![start], vec![])] {
        let mut computer = Computer::new("UTC");
        computer.on(&work, at("2027-01-10T01:00"), at("2027-01-10T13:00"));
        computer.runs.clear();
        computer.on(&work, start, start + HOUR);
        assert_eq!((computer.runs, computer.missed), (runs, missed), "{}", work.identifier);
    }
    // On again within the 15 minutes: the days before were missed, and this one runs.
    let mut computer = Computer::new("UTC");
    computer.on(&BACKUP, at("2027-01-10T12:00"), at("2027-01-10T13:00"));
    computer.on(&BACKUP, at("2027-01-13T02:35"), at("2027-01-13T03:00"));
    assert_eq!(
        (computer.runs, computer.missed),
        (vec![at("2027-01-13T02:35")], vec![2])
    );
}

#[test]
fn prc_4_1_case_7c_a_clock_that_moves_neither_repeats_the_work_nor_stops_it() {
    let mut computer = Computer::new("UTC");
    computer.on(&BACKUP, at("2027-01-10T02:00"), at("2027-01-10T03:00"));
    computer.on(&BACKUP, at("2027-01-10T02:00"), at("2027-01-11T02:00"));
    assert_eq!(computer.runs, [at("2027-01-10T02:30")]);

    let mut computer = Computer::new("UTC");
    computer.on(&BACKUP, at("2028-01-10T02:00"), at("2028-01-10T03:00"));
    computer.runs.clear();
    computer.on(&BACKUP, at("2027-01-10T12:00"), at("2027-01-12T12:00"));
    assert_eq!(computer.runs, [at("2027-01-11T02:30"), at("2027-01-12T02:30")]);
    assert_eq!(computer.missed, [0; 0]);
}

#[test]
fn prc_4_1_case_7h_a_change_of_zone_does_not_give_the_date_of_a_run_again() {
    // The work of 10 January runs in Tokyo; in Bogota it is still the 9th.
    for work in [BACKUP, RENEWAL] {
        let mut computer = Computer::new("Asia/Tokyo");
        computer.on(&work, at("2027-01-09T17:00"), at("2027-01-09T18:00"));
        computer.zone = Zone::named("America/Bogota").expect("a zone");
        computer.on(&work, at("2027-01-09T18:00"), at("2027-01-11T08:00"));
        assert_eq!(computer.runs, [at("2027-01-09T17:30"), at("2027-01-11T07:30")]);
        assert_eq!(computer.missed, [0; 0]);
    }
}

#[test]
fn prc_4_5_case_7h_a_new_quiet_hour_counts_from_the_next_time_it_arrives() {
    for work in [BACKUP, RENEWAL] {
        let mut computer = Computer::new("UTC");
        computer.hour = "23:00";
        computer.on(&work, at("2027-01-10T12:00"), at("2027-01-11T22:00"));
        computer.hour = "02:30";
        computer.on(&work, at("2027-01-11T22:00"), at("2027-01-12T12:00"));
        assert_eq!(computer.runs, [at("2027-01-10T23:00"), at("2027-01-12T02:30")]);
        // To an hour that comes later on the day of a run: one run on each date.
        computer.hour = "23:00";
        computer.on(&work, at("2027-01-12T12:00"), at("2027-01-14T00:00"));
        assert_eq!(computer.runs[2..], [at("2027-01-13T23:00")]);
        assert_eq!(computer.missed, [0; 0]);
    }
}

#[test]
fn prc_4_5_what_was_missed_before_a_new_quiet_hour_is_still_told() {
    let start = at("2027-01-13T09:00");
    for (work, runs, missed) in [(BACKUP, vec![], vec![2]), (RENEWAL, vec![start], vec![])] {
        let mut computer = Computer::new("UTC");
        computer.hour = "23:00";
        computer.on(&work, at("2027-01-11T12:00"), at("2027-01-11T13:00"));
        computer.hour = "10:00";
        computer.on(&work, start, start + MINUTE * 30);
        assert_eq!((computer.runs, computer.missed), (runs, missed), "{}", work.identifier);
    }
}

#[test]
fn prc_4_6_case_7i_a_new_zone_counts_from_the_next_time_the_hour_arrives() {
    for work in [BACKUP, RENEWAL] {
        let mut computer = Computer::new("America/Bogota");
        computer.on(&work, at("2027-01-10T06:00"), at("2027-01-10T20:00"));
        computer.zone = Zone::named("Asia/Tokyo").expect("a zone");
        computer.on(&work, at("2027-01-10T20:00"), at("2027-01-12T12:00"));
        assert_eq!(computer.runs, [at("2027-01-10T07:30"), at("2027-01-11T17:30")]);
        assert_eq!(computer.missed, [0; 0]);
    }
}

#[test]
fn prc_4_6_case_7j_what_was_missed_is_counted_in_the_old_zone_up_to_the_start() {
    let start = at("2027-01-12T09:00");
    for (work, runs, missed) in [(BACKUP, vec![], vec![2]), (RENEWAL, vec![start], vec![])] {
        let mut computer = Computer::new("America/Bogota");
        computer.on(&work, at("2027-01-10T18:00"), at("2027-01-10T20:00"));
        computer.zone = Zone::named("Asia/Tokyo").expect("a zone");
        // In Tokyo the hour came only once in that time.
        computer.on(&work, start, start + HOUR);
        assert_eq!((computer.runs, computer.missed), (runs, missed), "{}", work.identifier);
    }
}

#[test]
fn prc_4_6_the_clock_change_of_a_zone_without_a_name_is_no_new_zone() {
    let mut computer = Computer::new("UTC");
    computer.zone = Zone::of_variable("<+01>-1<+02>,M3.5.0,M10.5.0/3").expect("a zone");
    computer.on(&BACKUP, at("2027-03-26T12:00"), at("2027-03-29T12:00"));
    let expected = ["2027-03-27T01:30", "2027-03-28T01:00", "2027-03-29T00:30"];
    assert_eq!((computer.runs, computer.missed), (expected.map(at).into(), vec![]));
}

#[test]
fn prc_4_7_case_7k_work_that_might_still_start_is_work_of_the_new_hour() {
    for work in [BACKUP, RENEWAL] {
        // Changed at 02:30, before the work began.
        let mut computer = Computer::new("UTC");
        computer.on(&work, at("2027-01-10T12:00"), at("2027-01-11T02:30"));
        computer.hour = "03:00";
        computer.on(&work, at("2027-01-11T02:30"), at("2027-01-11T12:00"));
        assert_eq!((computer.runs, computer.missed), (vec![at("2027-01-11T03:00")], vec![]));

        // Off at 02:29, and on again with another hour. After 02:45 the old one was missed.
        for (start, missed) in [("02:40", false), ("02:45", false), ("02:46", true)] {
            let start = at(&format!("2027-01-11T{start}"));
            let mut computer = Computer::new("UTC");
            computer.on(&work, at("2027-01-10T12:00"), at("2027-01-11T02:29"));
            computer.hour = "05:00";
            computer.on(&work, start, at("2027-01-11T12:00"));
            let late = missed && !work.pauses;
            assert_eq!(computer.runs, [if late { start } else { at("2027-01-11T05:00") }]);
            let told = if missed && work.pauses { vec![1] } else { vec![] };
            assert_eq!(computer.missed, told);
        }
        // The same with another zone, where 02:30 comes an hour later.
        let mut computer = Computer::new("Europe/Madrid");
        computer.on(&work, at("2027-01-10T12:00"), at("2027-01-11T01:29"));
        computer.zone = Zone::named("Europe/London").expect("a zone");
        computer.on(&work, at("2027-01-11T01:40"), at("2027-01-11T12:00"));
        assert_eq!((computer.runs, computer.missed), (vec![at("2027-01-11T02:30")], vec![]));
    }
}

#[test]
fn prc_4_7_days_missed_before_a_change_are_told_once_even_if_the_first_look_told_nobody() {
    let mut computer = Computer::new("UTC");
    computer.on(&BACKUP, at("2027-01-08T12:00"), at("2027-01-08T13:00"));
    computer.hour = "05:00";
    // Three quiet hours came; the last one is still within its 15 minutes.
    for minutes in [40, 50] {
        let now = at("2027-01-11T02:00") + MINUTE * minutes;
        let missed_days = 2;
        let until = at("2027-01-11T05:00");
        assert_eq!(computer.decide(&BACKUP, now), Decision::Wait { until, missed_days });
    }
    computer.on(&BACKUP, at("2027-01-11T02:51"), at("2027-01-11T12:00"));
    assert_eq!(
        (computer.runs, computer.missed),
        (vec![at("2027-01-11T05:00")], vec![2])
    );
}

#[test]
fn prc_4_1_weekly_work_runs_every_seven_days() {
    let weekly = Work {
        every_days: 7,
        ..RENEWAL
    };
    let mut computer = Computer::new("UTC");
    computer.on(&weekly, at("2027-01-10T00:00"), at("2027-01-25T00:00"));
    assert_eq!(
        computer.runs,
        [at("2027-01-10T02:30"), at("2027-01-17T02:30"), at("2027-01-24T02:30")]
    );
}

#[test]
fn prc_4_1_a_wait_ends_at_the_next_run() {
    for (zone, start) in [("UTC", "2027-01-10T02:31"), ("Europe/Madrid", "2027-03-27T12:00")] {
        for work in [BACKUP, RENEWAL] {
            let mut computer = Computer::new(zone);
            let Decision::Wait { until, .. } = computer.decide(&work, at(start)) else {
                unreachable!("new work waits");
            };
            computer.on(&work, at(start), at(start) + DAY * 2);
            assert_eq!(computer.runs.first(), Some(&until), "{zone}");
        }
    }
}

#[test]
fn prc_4_4_case_21_a_clock_moved_10_minutes_is_found() {
    let start = FixedClock::at_unix_seconds(1_800_000_000).now();
    for forward in [true, false] {
        let clock = ManualClock::at(start);
        let mut watch = ClockWatch::default();
        assert_eq!(watch.check(&clock, &clock), ClockCheck::NothingNew);
        assert_eq!(watch.answer(start + MINUTE, &clock, &clock), ClockCheck::Right);
        clock.advance(DAY * 30);
        assert_eq!(watch.check(&clock, &clock), ClockCheck::NothingNew);
        let ten = MINUTE * 10;
        clock.move_system_clock(if forward { clock.now() + ten } else { clock.now() - ten });
        assert_eq!(watch.check(&clock, &clock), ClockCheck::Moved);
        // The notice stays until a trusted answer agrees with the clock.
        assert_eq!(watch.answer(start + DAY * 30, &clock, &clock), ClockCheck::Moved);
        clock.move_system_clock(start + DAY * 30);
        assert_eq!(watch.check(&clock, &clock), ClockCheck::NothingNew);
        assert_eq!(watch.answer(start + DAY * 30, &clock, &clock), ClockCheck::Right);
    }
}

#[test]
fn prc_4_4_after_a_start_only_a_clock_before_the_last_answer_is_wrong() {
    let start = FixedClock::at_unix_seconds(1_800_000_000).now();
    let watch = ClockWatch::after_start(Some(start));
    for (now, expected) in [
        (start - MINUTE * 6, ClockCheck::Moved),
        (start - MINUTE * 5, ClockCheck::NothingNew),
        (start + DAY * 365, ClockCheck::NothingNew),
    ] {
        let clock = ManualClock::at(now);
        assert_eq!(watch.check(&clock, &clock), expected);
    }
}

#[test]
fn arc_2_5_case_7_the_schedule_of_every_version_is_read_and_written_the_same() {
    let example = include_bytes!("../contract/examples/schedule-1.json");
    let disk = SimulatedDisk::new();
    let file = FileName::new(SCHEDULE_FILE).expect("a file name");
    assert_eq!(Memory::read(&disk), Ok(Memory::default()));
    disk.write(&file, example).expect("written");
    let memory = Memory::read(&disk).expect("read");
    assert_eq!(memory.trusted(), Some(at("2027-01-15T01:31")));
    disk.remove(&file).expect("removed");
    memory.keep(&disk).expect("kept");
    assert_eq!(disk.read(&file), Ok(Some(example.to_vec())));
    disk.write(&file, b"{\"version\":2,\"work\":{}}").expect("written");
    assert!(Memory::read(&disk).is_err());
}

#[test]
fn prc_7_4_the_schema_of_the_schedule_names_its_fields() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../contract/schedule-1.schema.json")).expect("JSON");
    let example: serde_json::Value =
        serde_json::from_str(include_str!("../contract/examples/schedule-1.json")).expect("JSON");
    let names =
        |value: &serde_json::Value| -> Vec<String> { value.as_object().expect("an object").keys().cloned().collect() };
    assert_eq!(names(&example), names(&schema["properties"]));
    let work = &schema["properties"]["work"]["additionalProperties"]["properties"];
    assert_eq!(names(&example["work"]["backup"]), names(work));
}

#[test]
fn dlv_6_6_work_that_is_asked_for_once_keeps_the_earliest_instant_at_which_it_waits_no_longer() {
    let work = Work {
        identifier: "certificate-ceyx",
        pauses: true,
        every_days: 1,
    };
    let zones = ["UTC", "Europe/Madrid"].map(|name| Zone::named(name).expect("a zone"));
    let hour = HourOfDay::parse("02:30").expect("an hour");
    let quiet = |zone| QuietTime { hour, zone };
    let now = at("2027-01-15T08:00");
    let mut memory = Memory::default();
    assert_eq!(memory.of(&work, now, quiet(&zones[0])).ends, None);
    for (asked, kept) in [(9, 9), (5, 5), (7, 5)] {
        memory.ask(&work, now + DAY * asked, now, quiet(&zones[0]));
        assert_eq!(memory.of(&work, now, quiet(&zones[0])).ends, Some(now + DAY * kept));
    }
    // Also after another zone, a clock that was wrong and a new start.
    let disk = SimulatedDisk::new();
    memory.keep(&disk).expect("kept");
    let mut memory = Memory::read(&disk).expect("read");
    for (now, zone) in [(now, &zones[1]), (now - DAY * 90, &zones[1])] {
        let ends = at("2027-01-15T08:00") + DAY * 5;
        assert_eq!(memory.of(&work, now, quiet(zone)).ends, Some(ends));
    }
    memory.forget(&work);
    assert!(!memory.knows(&work));
}

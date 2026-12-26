//! Which backups are kept (BKP-1.1), and the recovery key as a person reads it (BKP-2.2, BKP-2.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::{BackupInstant, Good, Kept, RecoveryGroups, sheet_code, to_delete};
use ornis_clock::Zone;
use ornis_random::{Randomness, RandomnessError, SystemRandomness};
use std::collections::BTreeSet;
use std::time::Duration;
use support::{Keys, at};

const DEFAULT: Kept = Kept { daily: 7, weekly: 4 };

fn zone() -> Zone {
    Zone::named("America/Bogota").expect("a zone")
}

/// The night of so many days after Monday 2 November 2026, at 02:30 in Bogota.
fn night(day: u64) -> BackupInstant {
    BackupInstant::of(at("2026-11-02T07:30:00.000Z").time() + Duration::from_secs(day * 86_400))
}

fn good(instant: BackupInstant) -> Good {
    Good { instant, is_good: true }
}

fn failed(instant: BackupInstant) -> Good {
    Good {
        instant,
        is_good: false,
    }
}

#[test]
fn bkp_1_1_the_last_7_days_and_the_last_of_each_of_4_weeks_before_them() {
    let all: Vec<Good> = (0..60).map(|day| good(night(day))).collect();
    let deleted: BTreeSet<BackupInstant> = to_delete(&all, night(59), DEFAULT, &zone()).into_iter().collect();
    let kept: Vec<u64> = (0..60).filter(|day| !deleted.contains(&night(*day))).collect();
    // Day 53 is a Friday: before it, the last of its own week is Thursday, and then come three Sundays.
    assert_eq!(kept, [34, 41, 48, 52, 53, 54, 55, 56, 57, 58, 59]);
    // Night after night, what one night deletes is never missed the next one.
    let mut left: Vec<Good> = Vec::new();
    for day in 0..60 {
        left.push(good(night(day)));
        let deleted = to_delete(&left, night(day), DEFAULT, &zone());
        left.retain(|backup| !deleted.contains(&backup.instant));
    }
    assert_eq!(left.len(), 11);
}

#[test]
fn bkp_1_1_case_6b_seven_nights_that_fail_delete_nothing_and_the_next_good_one_deletes_them() {
    let week: Vec<Good> = (0..7).map(|day| good(night(day))).collect();
    let nights: Vec<Good> = (7..14).map(|day| failed(night(day))).collect();
    let mut all = [week, nights.clone()].concat();
    assert_eq!(to_delete(&all, night(13), DEFAULT, &zone()), []);
    all.push(good(night(14)));
    let mut expected: Vec<BackupInstant> = nights.iter().map(|backup| backup.instant).collect();
    expected.sort();
    // The first of the seven days is the last one of no week before the others: its week has later ones.
    let deleted = to_delete(&all, night(14), DEFAULT, &zone());
    assert_eq!(deleted, [vec![], expected].concat());
}

#[test]
fn bkp_1_1_and_bkp_1_2_the_last_of_a_day_counts_by_the_day_of_the_zone() {
    // 23:30 and 00:30 in Bogota are one day in UTC and two there.
    let (late, early) = (at("2026-12-26T04:30:00.000Z"), at("2026-12-26T05:30:00.000Z"));
    let one = Kept { daily: 1, weekly: 0 };
    assert_eq!(to_delete(&[good(late), good(early)], early, one, &zone()), [late]);
    let two = Kept { daily: 2, weekly: 0 };
    assert_eq!(to_delete(&[good(late), good(early)], early, two, &zone()), []);
    // One made by hand at noon takes the place of that of the night.
    let noon = at("2026-12-26T17:00:00.000Z");
    assert_eq!(to_delete(&[good(early), good(noon)], noon, two, &zone()), [early]);
}

#[test]
fn bkp_1_8_fewer_backups_are_deleted_only_with_the_next_good_one() {
    let all: Vec<Good> = (0..7).map(|day| good(night(day))).collect();
    let fewer = Kept { daily: 2, weekly: 0 };
    assert_eq!(to_delete(&all, night(6), fewer, &zone()).len(), 5);
    let then = [all, vec![failed(night(7))]].concat();
    assert_eq!(to_delete(&then, night(7), fewer, &zone()), []);
}

/// A clock that was ahead: what it made neither takes the place of the new one nor stops the deletion.
#[test]
fn bkp_1_1_backups_of_a_later_instant_take_no_place_and_stay_until_their_date_passes() {
    let one = Kept { daily: 1, weekly: 0 };
    let new = night(10);
    for ahead in [good(night(40)), failed(night(40))] {
        let all = [good(night(9)), ahead, good(new), failed(night(8))];
        assert_eq!(to_delete(&all, new, one, &zone()), [night(8), night(9)]);
        // Once its date passed it is one like any other.
        let later = [good(new), ahead, good(night(41))];
        assert_eq!(to_delete(&later, night(41), one, &zone()), [new, night(40)]);
    }
}

/// The night in which the clock of New York goes back, 1 November 2026: 25 hours are one day.
#[test]
fn bkp_1_1_the_days_of_the_choice_follow_the_change_of_the_hour() {
    let zone = Zone::named("America/New_York").expect("a zone");
    let made = [
        "2026-10-31T06:30:00.000Z",
        "2026-11-01T04:30:00.000Z",
        "2026-11-02T04:30:00.000Z",
        "2026-11-02T07:30:00.000Z",
    ];
    let [saturday, midnight, before_midnight, monday] = made.map(at);
    let all = [saturday, midnight, before_midnight, monday].map(good);
    // 00:30 and 23:30 of that Sunday are 24 hours apart, and one day.
    let two = Kept { daily: 2, weekly: 0 };
    assert_eq!(to_delete(&all, monday, two, &zone), [saturday, midnight]);
    let three = Kept { daily: 3, weekly: 0 };
    assert_eq!(to_delete(&all, monday, three, &zone), [midnight]);
}

struct Fixed(u64);

impl Randomness for Fixed {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomnessError> {
        bytes.copy_from_slice(&self.0.to_be_bytes());
        Ok(())
    }
}

#[test]
fn bkp_2_2_the_recovery_key_in_numbered_groups_and_the_one_that_is_asked_for() {
    let keys = Keys::new();
    let text = keys.recovery.expose();
    let groups = RecoveryGroups::of(&text).expect("a key");
    let all: Vec<&str> = groups.groups().collect();
    assert_eq!(all.concat(), *text);
    assert!(all[..all.len() - 1].iter().all(|group| group.len() == 4));
    let asked: BTreeSet<usize> = (0..500)
        .map(|drawn| groups.choose(&Fixed(drawn)).expect("chosen"))
        .collect();
    assert_eq!(asked.last(), Some(&(all.len() - 1)), "never the last group");
    let first = *asked.first().expect("a group");
    assert!(
        all[..first - 1].concat().starts_with("AGE-SECRET-KEY-PQ-1"),
        "never of the fixed beginning"
    );
    let number = groups.choose(&SystemRandomness).expect("chosen");
    let right = all[number - 1];
    let typed = format!(" {} {}\n", right[..2].to_lowercase(), &right[2..]);
    assert!(groups.is_group(number, &typed));
    for wrong in ["", &right[1..], "AGE-"] {
        assert!(!groups.is_group(number, wrong), "{wrong}");
    }
    assert!(!groups.is_group(0, all[0]) && !groups.is_group(all.len() + 1, ""));
    assert!(RecoveryGroups::of("AGE-SECRET-KEY-PQ-1").is_err());
}

#[test]
fn bkp_2_3_the_code_of_the_sheet_holds_both_in_the_alphanumeric_mode() {
    let keys = Keys::new();
    let (groups, signer) = (
        RecoveryGroups::of(&keys.recovery.expose()).expect("a key"),
        keys.signing.signer(),
    );
    let code = sheet_code(Some(&groups), &signer);
    let is_alphanumeric = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit() || b" $%*+-./:".contains(&byte);
    assert!(code.bytes().all(is_alphanumeric), "{}", code.len());
    let parts: Vec<&str> = code.split(':').collect();
    assert_eq!((parts.len(), parts[0], parts[1]), (3, "ORNIS1", groups.text()));
    assert_eq!(parts[2], signer.fingerprint().to_hex().to_uppercase());
    assert_eq!(*sheet_code(None, &signer), format!("ORNIS1::{}", parts[2]));
}

#[test]
fn bkp_2_2_and_sec_2_2_no_key_shows_itself() {
    let keys = Keys::new();
    let groups = RecoveryGroups::of(&keys.recovery.expose()).expect("a key");
    let shown = format!(
        "{:?} {:?} {:?} {groups:?}",
        keys.installation, keys.recovery, keys.signing
    );
    assert_eq!(
        shown,
        "InstallationKey(..) RecoveryKey(..) SigningKey(..) RecoveryGroups(..)"
    );
}

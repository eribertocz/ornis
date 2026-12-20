//! The clock interface (ENG-1.7).

use ornis_clock::{Clock, FixedClock, SystemClock};
use std::time::{Duration, SystemTime};

#[test]
fn eng_1_7_a_fixed_clock_gives_the_time_it_was_set_to() {
    let clock = FixedClock::at_unix_seconds(1_800_000_000);
    assert_eq!(clock.now(), SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000));
    assert_eq!(clock.now(), clock.now());
}

#[test]
fn eng_1_7_a_later_fixed_clock_moves_by_the_elapsed_time() {
    let clock = FixedClock::at_unix_seconds(100);
    assert_eq!(
        clock.later(Duration::from_secs(5)).now(),
        FixedClock::at_unix_seconds(105).now()
    );
}

#[test]
fn eng_1_7_the_system_clock_reads_the_time_of_the_system() {
    assert!(SystemClock.now() > SystemTime::UNIX_EPOCH);
}

#[test]
fn eng_1_7_a_deadline_has_time_left_until_it_passes() {
    use ornis_clock::Deadline;
    assert!(Deadline::after(Duration::from_secs(60)).remaining().is_some());
    assert!(Deadline::after(Duration::ZERO).remaining().is_none());
}

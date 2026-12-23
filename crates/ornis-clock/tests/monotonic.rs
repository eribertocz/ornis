//! Lifetimes follow the monotonic clock (PRC-4.4). Both implementations pass one suite.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::{Clock, FixedClock, Lifetime, ManualClock, Monotonic, SystemMonotonic};
use std::time::Duration;

/// What every monotonic clock keeps; `pass` lets some time pass.
fn conformance(clock: &dyn Monotonic, pass: &dyn Fn()) {
    let lifetime = Lifetime::starting_now(clock, Duration::from_secs(3_600));
    let mut last = clock.elapsed();
    for _ in 0..5 {
        pass();
        let now = clock.elapsed();
        assert!(now > last, "{now:?} after {last:?}");
        last = now;
    }
    assert!(lifetime.remaining(clock).expect("an hour has not passed") < Duration::from_secs(3_600));
    assert_eq!(Lifetime::starting_now(clock, Duration::ZERO).remaining(clock), None);
    assert!(Lifetime::starting_now(clock, Duration::MAX).remaining(clock).is_some());
}

#[test]
fn arc_2_2_every_monotonic_clock_passes_the_same_suite() {
    conformance(&SystemMonotonic::new(), &|| {
        std::thread::sleep(Duration::from_millis(30))
    });
    let manual = ManualClock::at(FixedClock::at_unix_seconds(1).now());
    conformance(&manual, &|| manual.advance(Duration::from_millis(1)));
}

/// `CLOCK_BOOTTIME` is the clock of `/proc/uptime`; two readers have the same fixed moment.
#[cfg(target_os = "linux")]
#[test]
fn prc_4_4_the_monotonic_clock_counts_from_the_start_of_the_computer() {
    let uptime = || {
        let text = std::fs::read_to_string("/proc/uptime").expect("readable");
        let seconds = text.split_whitespace().next().expect("a number").parse();
        Duration::from_secs_f64(seconds.expect("a number"))
    };
    let first = SystemMonotonic::new();
    std::thread::sleep(Duration::from_millis(30));
    let second = SystemMonotonic::new();
    let before = uptime();
    for clock in [first, second] {
        assert!(clock.elapsed() >= before && clock.elapsed() < before + Duration::from_secs(20));
    }
}

#[test]
fn prc_4_4_a_lifetime_ignores_the_system_clock() {
    let clock = ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now());
    let lifetime = Lifetime::starting_now(&clock, Duration::from_secs(600));
    clock.move_system_clock(FixedClock::at_unix_seconds(1_900_000_000).now());
    assert_eq!(lifetime.remaining(&clock), Some(Duration::from_secs(600)));
    clock.move_system_clock(FixedClock::at_unix_seconds(1).now());
    clock.advance(Duration::from_secs(599));
    assert_eq!(lifetime.remaining(&clock), Some(Duration::from_secs(1)));
    clock.advance(Duration::from_secs(1));
    assert_eq!(lifetime.remaining(&clock), None);
}

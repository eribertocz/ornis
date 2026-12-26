//! When the certificate of a public authority is renewed, and what a person sees when it is not (NET-3.4, NET-3.10).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/domain.rs"]
mod domain;
#[path = "support/public.rs"]
mod public;

use domain::address;
use ornis::domain::{Entry, Orders, Renewal, Trouble, renewal_of};
use ornis::network::{Change, Look};
use ornis_acme::{AcmeError, SimulatedFault, Window};
use ornis_authority::Validity;
use ornis_catalog::ErrorMessage;
use ornis_certificates::Invalid;
use ornis_clock::Zone;
use ornis_notices::{Cause, CertificateLevel};
use ornis_random::{CountingRandomness, FailingRandomness, SystemRandomness};
use public::{DAY, Dns, HOUR, SERVICES, World, found, renewed};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime};

const NAME: &str = "data.ornis.example.com";

fn renewal(world: &World) -> Renewal {
    let orders = Orders::read(&world.state).expect("the orders");
    orders.of(NAME).renewal.expect("a renewal")
}

/// An installation whose certificates last 45 days and were given now, with the window that begins and ends so many days
/// from now.
fn of_45_days(test: &str, window: Option<(u32, u32)>) -> World {
    let world = World::new(test);
    world.authority.set_lifetime(DAY * 45);
    let now = world.now();
    world.authority.set_window(window.map(|(start, end)| Window {
        start: now + DAY * start,
        end: now + DAY * end,
        ask_again: None,
    }));
    world.settle_and_tell(&mut world.watch());
    assert!(world.has_all());
    world.authority.take_calls();
    world
}

#[test]
fn net_3_4_a_certificate_of_45_days_is_renewed_in_its_window() {
    let world = of_45_days("window", Some((20, 22)));
    let mut watch = world.watch();
    let first = world.now();
    world.settle(&mut watch);
    let orders = Orders::read(&world.state).expect("the orders");
    let instants = SERVICES.map(|(_, name)| orders.of(name).renewal.expect("a renewal").at);
    // Each service has an instant of its own.
    let at = instants.into_iter().min().expect("an instant");
    assert!(at >= first + DAY * 20 - HOUR && at <= first + DAY * 22 + HOUR, "{at:?}");
    let (mut asked, mut hours) = (0, 0);
    while world.now() + HOUR < at {
        assert!(renewed(&world.settle(&mut watch)).is_empty());
        asked += world
            .authority
            .take_calls()
            .iter()
            .filter(|call| *call == "window")
            .count();
        world.domain.clock.advance(HOUR);
        hours += 1;
    }
    // Every 6 hours for each of the three.
    let times = hours / 6;
    assert!(
        asked >= 3 * (times - 1) && asked <= 3 * (times + 1),
        "{asked} in {hours} hours"
    );
    world.domain.clock.advance(DAY * 3);
    let changes = world.settle(&mut watch);
    assert_eq!(renewed(&changes).len(), 3, "{changes:?}");
    assert!(found(&changes).is_empty(), "{changes:?}");
    // The new one says which it replaces.
    let replaced = world.authority.replaced();
    assert_eq!(replaced.iter().filter(|replaced| replaced.is_some()).count(), 3);
}

#[test]
fn net_3_10_a_window_in_the_past_means_now_and_never_more_than_once_a_day() {
    let world = of_45_days("past", None);
    let now = world.now();
    world.authority.set_window(Some(Window {
        start: now - DAY * 3,
        end: now - DAY,
        ask_again: None,
    }));
    let mut watch = world.watch();
    // The day of the certificate has to end first.
    world.domain.clock.advance(DAY + HOUR);
    let mut times = 0;
    for _ in 0..(5 * 24) {
        times += renewed(&world.settle(&mut watch)).len();
        world.domain.clock.advance(HOUR);
    }
    assert!((3 * 4..=3 * 5).contains(&times), "{times} renewals in 5 days");
}

#[test]
fn net_3_10_case_6m_during_the_day_after_a_certificate_only_an_administrator_asks_for_another() {
    let world = of_45_days("day", None);
    let now = world.now();
    world.authority.set_window(Some(Window {
        start: now - DAY * 3,
        end: now - DAY,
        ask_again: None,
    }));
    let mut watch = world.watch();
    world.domain.clock.advance(HOUR * 7);
    assert!(renewed(&world.settle_and_tell(&mut watch)).is_empty());
    assert!(world.shown.try_again(world.now(), None));
    assert_eq!(renewed(&world.settle_and_tell(&mut watch)).len(), 3);
    // That one begins the day again.
    world.domain.clock.advance(HOUR * 7);
    assert!(renewed(&world.settle(&mut watch)).is_empty());
}

#[test]
fn net_3_10_without_a_window_or_with_one_without_sense_two_thirds_of_the_life_decide() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let validity = Validity {
        not_before: now,
        not_after: now + DAY * 45,
    };
    let window = |start, end| {
        Some(Window {
            start,
            end,
            ask_again: None,
        })
    };
    let without_sense = [
        None,
        window(now + DAY * 20, now + DAY * 10),
        window(now + DAY * 20, now + DAY * 20),
        window(now + DAY * 45, now + DAY * 50),
    ];
    for window in without_sense {
        let renewal = renewal_of(("mark", validity), window, None, now, &SystemRandomness);
        assert_eq!((renewal.at, renewal.window), (now + DAY * 30, None), "{window:?}");
        assert_eq!(renewal.ask_again, now + HOUR * 6);
    }
    // One before the certificate is now.
    let old = SystemTime::UNIX_EPOCH;
    let past = renewal_of(("mark", validity), window(old, old + DAY), None, now, &SystemRandomness);
    assert_eq!(past.at, now);
    // A source of randomness that fails renews at two thirds.
    let failed = renewal_of(
        ("mark", validity),
        window(now, now + DAY),
        None,
        now,
        &FailingRandomness,
    );
    assert_eq!(failed.at, now + DAY * 30);
}

#[test]
fn net_3_10_the_instant_is_one_at_random_that_stays_while_the_window_is_the_same() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let validity = Validity {
        not_before: now,
        not_after: now + DAY * 45,
    };
    let window = |wait| {
        Some(Window {
            start: now + DAY * 20,
            end: now + DAY * 22,
            ask_again: wait,
        })
    };
    let drawn: BTreeSet<_> = (0..20)
        .map(|_| renewal_of(("mark", validity), window(None), None, now, &SystemRandomness).at)
        .collect();
    assert!(drawn.len() > 10, "{drawn:?}");
    let first = renewal_of(
        ("mark", validity),
        window(None),
        None,
        now,
        &CountingRandomness::starting_at(1),
    );
    let again = |certificate, window| {
        renewal_of(
            (certificate, validity),
            window,
            Some(&first),
            now + HOUR,
            &CountingRandomness::starting_at(99),
        )
        .at
    };
    assert_eq!(again("mark", window(None)), first.at);
    assert_ne!(again("another", window(None)), first.at);
    // When it is asked again is what the authority says, within a minute and a day.
    for (said, kept) in [(0, 60), (3_600, 3_600), (90 * 86_400, 86_400)] {
        let wait = window(Some(Duration::from_secs(said)));
        let renewal = renewal_of(("mark", validity), wait, None, now, &SystemRandomness);
        assert_eq!(renewal.ask_again, now + Duration::from_secs(kept));
    }
}

#[test]
fn net_3_10_a_computer_that_slept_through_the_instant_renews_when_it_wakes_up() {
    let world = of_45_days("asleep", Some((20, 22)));
    let mut watch = world.watch();
    world.settle(&mut watch);
    world.domain.clock.advance(DAY * 40);
    assert_eq!(renewed(&world.settle_and_tell(&mut watch)).len(), 3);
    // Also when the certificate ended meanwhile.
    world.domain.clock.advance(DAY * 80);
    assert_eq!(renewed(&world.settle(&mut world.watch())).len(), 3);
}

#[test]
fn net_3_10_the_clock_of_a_computer_that_was_wrong_closes_no_door() {
    let world = of_45_days("clock", None);
    let right = world.now();
    world.domain.clock.move_system_clock(right + DAY * 3_650);
    world.settle(&mut world.watch());
    world.domain.clock.move_system_clock(right + DAY * 2);
    let mut watch = world.watch();
    world.settle(&mut watch);
    let renewal = renewal(&world);
    assert!(
        renewal.at < right + DAY * 45 && renewal.ask_again <= world.now() + DAY,
        "{renewal:?}"
    );
}

#[test]
fn dlv_6_6_a_program_that_ends_before_it_tells_a_service_tells_it_at_its_next_start_and_then_no_more() {
    let world = World::new("untold");
    world.settle_and_tell(&mut world.watch());
    let own: BTreeSet<_> = SERVICES.map(|(owner, _)| Some(world.validity(owner).not_after)).into();
    world.domain.clock.advance(DAY * 61);
    assert_eq!(renewed(&world.settle(&mut world.watch())).len(), 3);
    // It ends here, and nobody read what it told.
    let mut watch = world.watch();
    let again = world.settle(&mut watch);
    let ends: BTreeSet<_> = renewed(&again).into_iter().map(|renewed| renewed.before).collect();
    assert_eq!(ends, own, "that of the certificate that each may still show");
    assert_eq!(renewed(&again).len(), 3);
    for _ in 0..10 {
        world.domain.clock.advance(Duration::from_secs(60));
        assert!(renewed(&world.settle(&mut watch)).is_empty());
    }
    assert!(
        renewed(&world.settle(&mut world.watch())).is_empty(),
        "it was surely done"
    );
}

#[test]
fn net_3_9_4_the_wait_of_ornis_and_that_of_the_authority_are_two_and_a_person_ends_only_the_first() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let mut entry = Entry::default();
    (0..5).for_each(|_| entry.failed(now, Trouble::DnsAbsent));
    entry.limited(now, now + HOUR);
    assert!(!entry.may_ask(now + HOUR * 15) && entry.may_ask(now + HOUR * 16));
    // A short limit does not make the long wait one that nobody shortens.
    entry.again();
    assert!(!entry.may_ask(now + HOUR / 2) && entry.may_ask(now + HOUR));
    entry.limited(now, now + DAY * 3);
    entry.limited(now, now + HOUR);
    entry.again();
    assert!(!entry.may_ask(now + DAY * 2) && entry.may_ask(now + DAY * 3));
}

fn limited(world: &World, wait: Duration) {
    let limit = AcmeError::Limit(world.now() + wait);
    world.authority.set_fault(Some(SimulatedFault::Every(limit)));
}

/// The names whose certificate has the notice `level` in `changes`, and those whose notice is solved.
fn noticed(changes: &[Change], level: CertificateLevel) -> [BTreeSet<&str>; 2] {
    let (mut told, mut solved) = (BTreeSet::new(), BTreeSet::new());
    for change in changes {
        match change {
            Change::Found(Cause::Certificate { name, level: found }) if *found == level => told.insert(name.as_str()),
            Change::Solved(Cause::Certificate { name, .. }) => solved.insert(name.as_str()),
            _ => false,
        };
    }
    [told, solved]
}

/// The code of what the console says of each name.
fn codes(world: &World) -> BTreeMap<String, Option<String>> {
    let errors = world.shown.errors(&address(), &Zone::named("UTC").expect("a zone"));
    let code = |error: &ErrorMessage| error.code().map(str::to_owned);
    errors.iter().map(|(name, error)| (name.clone(), code(error))).collect()
}

/// Every name with the code `code`.
fn all_with(code: &str) -> BTreeMap<String, Option<String>> {
    SERVICES
        .map(|(_, name)| (name.to_owned(), Some(code.to_owned())))
        .into()
}

#[test]
fn net_3_4_and_ntc_1_4_while_the_authority_says_to_wait_every_name_has_its_notice_also_after_a_new_start() {
    let names = BTreeSet::from(SERVICES.map(|(_, name)| name));
    // The question of the window answers with a limit from the first day, or it is an order that does.
    for (test, wait) in [("limited-window", DAY), ("limited-order", DAY * 31)] {
        let world = of_45_days(test, None);
        let mut watch = world.watch();
        for _ in 0..29 {
            if wait == DAY {
                limited(&world, DAY * 2);
            }
            assert!(found(&world.settle(&mut watch)).is_empty(), "nothing is due: {test}");
            assert!(codes(&world).is_empty(), "{test}");
            world.domain.clock.advance(DAY);
        }
        world.domain.clock.advance(DAY * 2);
        for (days, level) in [(8, CertificateLevel::LastThird), (0, CertificateLevel::Ending)] {
            limited(&world, DAY * 3);
            assert_eq!(
                noticed(&world.settle(&mut watch), level),
                [names.clone(), BTreeSet::new()],
                "{test}"
            );
            assert_eq!(codes(&world), all_with("ORN_NET_ACME_LIMIT"), "{test}");
            // A new start does not take the notice away, nor its cause.
            watch = world.watch();
            assert_eq!(
                noticed(&watch.look(), level),
                [names.clone(), BTreeSet::new()],
                "{test}"
            );
            assert_eq!(codes(&world), all_with("ORN_NET_ACME_LIMIT"), "{test}");
            world.domain.clock.advance(DAY * days);
        }
        world.authority.set_fault(None);
        world.domain.clock.advance(DAY * 4);
        let ended = world.settle(&mut watch);
        assert_eq!(
            noticed(&ended, CertificateLevel::Ending),
            [BTreeSet::new(), names.clone()],
            "{test}"
        );
        assert!(codes(&world).is_empty(), "{test}");
    }
}

#[test]
fn net_3_4_and_ntc_1_4_a_new_start_solves_no_notice_of_a_name_that_was_not_renewed() {
    let names = BTreeSet::from(SERVICES.map(|(_, name)| name));
    let world = of_45_days("severe", None);
    world.domain.clock.advance(DAY * 40);
    world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Unreachable)));
    let level = CertificateLevel::Ending;
    assert_eq!(
        noticed(&world.settle(&mut world.watch()), level),
        [names.clone(), BTreeSet::new()]
    );
    // Within its hour nothing is asked, and the reason is the same.
    assert_eq!(noticed(&world.watch().look(), level), [names, BTreeSet::new()]);
    assert_eq!(codes(&world), all_with("ORN_NET_ACME_UNREACHABLE"));
}

#[test]
fn net_3_4_and_ntc_1_4_a_name_whose_turn_did_not_come_yet_solves_no_notice() {
    let world = of_45_days("turn", None);
    world.domain.clock.advance(DAY * 40);
    world.helper.forbid();
    let level = CertificateLevel::Ending;
    assert_eq!(noticed(&world.settle(&mut world.watch()), level)[0].len(), 3);
    // After a new start one name waits for its DNS, and nobody asked for the others yet.
    world.helper.permit();
    world.helper.set_dns(Dns::Hides);
    assert_eq!(
        noticed(&world.watch().look(), level),
        [BTreeSet::new(), BTreeSet::new()]
    );
}

#[test]
fn net_3_9_3_an_order_that_ended_while_the_computer_was_off_is_asked_again_at_once() {
    let world = World::new("expired");
    world.helper.set_dns(Dns::Hides);
    world.watch().look();
    world.helper.set_dns(Dns::Works);
    world.helper.restart();
    world.authority.expire_orders();
    world.domain.clock.advance(DAY * 8);
    world.settle(&mut world.watch());
    assert!(world.has_all(), "{:?}", codes(&world));
}

#[test]
fn net_3_9_4_a_failure_with_a_clock_in_the_future_waits_no_longer_than_a_day() {
    let world = World::new("future");
    let right = world.now();
    world.domain.clock.move_system_clock(right + DAY * 30);
    world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Unreachable)));
    world.watch().look();
    world.authority.set_fault(None);
    world.domain.clock.move_system_clock(right);
    world.settle(&mut world.watch());
    assert!(world.has_all());
}

#[test]
fn net_3_4_a_renewal_that_fails_has_a_notice_at_one_third_and_a_severe_one_at_7_days() {
    let world = of_45_days("notices", None);
    let mut watch = world.watch();
    world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Unreachable)));
    let mut seen = Vec::new();
    for day in 0..45 {
        for change in world.settle(&mut watch) {
            if let Change::Found(Cause::Certificate { name, level }) = change
                && name == NAME
                && seen.last().is_none_or(|(_, last)| *last != level)
            {
                seen.push((day, level));
            }
        }
        world.domain.clock.advance(DAY);
    }
    // It begins an hour before it is given.
    assert_eq!(
        seen,
        [(30, CertificateLevel::LastThird), (38, CertificateLevel::Ending)]
    );
    world.authority.set_fault(None);
    let changes = world.settle(&mut watch);
    assert_eq!(renewed(&changes).len(), 3);
    for (_, name) in SERVICES {
        let solved = Change::Solved(Cause::Certificate {
            name: name.to_owned(),
            level: CertificateLevel::LastThird,
        });
        assert!(changes.contains(&solved), "{name}: {changes:?}");
    }
}

#[test]
fn net_3_4_a_renewal_that_goes_well_has_no_notice() {
    let world = of_45_days("quiet", None);
    let mut watch = world.watch();
    for _ in 0..90 {
        let changes = world.settle(&mut watch);
        assert!(found(&changes).is_empty(), "{changes:?}");
        world.domain.clock.advance(DAY);
    }
}

#[test]
fn net_3_10_an_authority_that_does_not_answer_about_the_window_leaves_what_it_said() {
    let world = of_45_days("deaf", Some((10, 11)));
    let mut watch = world.watch();
    world.settle(&mut watch);
    let said = renewal(&world);
    world
        .authority
        .set_fault(Some(SimulatedFault::Every(AcmeError::Unreachable)));
    world.domain.clock.advance(HOUR * 7);
    world.settle(&mut watch);
    let kept = renewal(&world);
    assert_eq!((kept.at, kept.window), (said.at, said.window));
    assert!(kept.ask_again > world.now());
    watch.look();
}

#[test]
fn prc_7_13_the_cause_of_a_failure_is_kept_whole() {
    let at = |seconds: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds);
    let invalid = [
        Invalid::Unreadable,
        Invalid::OtherKey,
        Invalid::NameMissing(NAME.to_owned()),
        Invalid::Dates {
            not_before: at(0),
            not_after: at(60),
        },
        Invalid::Chain,
    ];
    let authority = [
        AcmeError::Unreachable,
        AcmeError::Refused,
        AcmeError::Terms,
        AcmeError::Limit(at(60)),
        AcmeError::Gone,
    ];
    let here = [
        Trouble::DnsRefused,
        Trouble::NoPermission,
        Trouble::DnsAbsent,
        Trouble::Here,
    ];
    let all = invalid.map(Trouble::Invalid).into_iter();
    for trouble in all.chain(authority.map(Trouble::Authority)).chain(here) {
        let kept = serde_json::to_string(&trouble).expect("JSON");
        assert_eq!(serde_json::from_str::<Trouble>(&kept).expect("the same"), trouble);
    }
    let unknown = r#"{"word":"acme-limit","name":null,"from":null,"until":null}"#;
    assert!(serde_json::from_str::<Trouble>(unknown).is_err());
}

#[test]
fn net_3_10_case_6o_no_renewal_is_later_than_when_one_sixth_of_the_life_is_left() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let validity = Validity {
        not_before: now,
        not_after: now + DAY * 45,
    };
    let latest = now + DAY * 45 / 6 * 5;
    let at = |start, end| {
        let window = Window {
            start,
            end,
            ask_again: None,
        };
        renewal_of(("mark", validity), Some(window), None, now, &SystemRandomness).at
    };
    let end = validity.not_after;
    assert_eq!(at(end - HOUR, end), latest);
    for _ in 0..50 {
        for end in [end, end + DAY * 900] {
            let drawn = at(now + DAY * 30, end);
            assert!(drawn >= now + DAY * 30 && drawn <= latest, "{drawn:?}");
        }
    }
}

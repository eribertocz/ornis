//! Two orders that are confirmed together (ADM-7.1, ADM-1.7): exactly one begins, and the other hears that another one runs.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restore_orders.rs"]
mod orders;
#[path = "support/console.rs"]
mod support;

use orders::{RESTORE, back_up, check, order};
use serde_json::{Value, json};
use std::sync::mpsc::channel;
use std::time::Duration;
use support::{Bench, Browser};

const UNDO: (&str, &str) = ("POST", "/api/1/restore/undo");
const ROTATION: (&str, &str) = ("POST", "/api/1/keys/rotation");
const DEVICES: (&str, &str) = ("POST", "/api/1/address/devices");

type Order = ((&'static str, &'static str), Option<Value>);

/// Confirm `first` and `second`, each in its browser. The one that has the lock waits before it begins its task, until the other one has
/// the lock too or was answered: one of them begins, and no other task does.
fn only_one_begins(bench: &Bench, (mut eva, first): (Browser, Order), (mut other, second): (Browser, Order)) {
    for (browser, (order, content)) in [(&eva, first), (&other, second)] {
        assert_eq!(bench.give(browser, order, content).status, 403, "{order:?}");
    }
    bench.meeting.of(2);
    let confirm = |browser: &mut Browser| {
        let answer = bench.confirm(browser, "eva");
        bench.meeting.one_came();
        answer
    };
    let answers = std::thread::scope(|threads| {
        let first = threads.spawn(|| confirm(&mut eva));
        let second = threads.spawn(|| confirm(&mut other));
        [first, second].map(|one| one.join().expect("it ended"))
    });
    bench.meeting.of(0);
    let begun = answers.iter().filter(|answer| answer.is_err()).count();
    let refused = answers.iter().filter_map(|answer| answer.as_ref().ok());
    let codes: Vec<&Value> = refused.map(|refused| &refused["problem"]["code"]).collect();
    assert_eq!((begun, codes), (1, vec![&json!("ORN_ADM_BUSY")]), "{answers:?}");
}

#[test]
fn adm_7_1_of_two_restores_and_of_two_undos_that_are_confirmed_together_one_begins() {
    let bench = Bench::new("two-restores");
    let (eva, other) = (bench.enter("eva"), bench.enter("eva"));
    let file = back_up(&bench, &eva);
    bench.clock.advance(Duration::from_secs(60));
    for browser in [&eva, &other] {
        assert_eq!(check(&bench, browser, &file, None)["state"], "ready");
    }
    let restore = || (RESTORE, order(&file.1));
    only_one_begins(&bench, (eva, restore()), (other, restore()));
    let bench = bench.restore_meanwhile(|_| {});
    bench.clock.advance(Duration::from_secs(60));
    let (eva, other) = (bench.enter("eva"), bench.enter("eva"));
    let content = json!({ "recovery": null, "check_code": null, "without": null });
    let undo = || (UNDO, Some(content.clone()));
    only_one_begins(&bench, (eva, undo()), (other, undo()));
}

/// The one that begins goes on until both were answered.
#[test]
fn adm_7_1_of_two_rotations_that_are_confirmed_together_one_begins() {
    let bench = Bench::new("two-rotations");
    let (eva, other) = (bench.enter("eva"), bench.enter("eva"));
    let (go_on, goes_on) = channel::<()>();
    let waits = Box::new(move || {
        let _end = goes_on.recv_timeout(Duration::from_secs(60));
    });
    *bench.world.happens.lock().expect("no panic") = Some(("make-computer-keys", waits));
    let typed = bench.world.rotating.typed().to_string();
    let rotate = || (ROTATION, Some(json!({ "recovery": typed, "with_root": false })));
    only_one_begins(&bench, (eva, rotate()), (other, rotate()));
    assert!(bench.world.happens.lock().expect("no panic").is_some() || go_on.send(()).is_ok());
}

#[test]
fn adm_7_1_of_two_openings_that_are_confirmed_together_one_begins() {
    let bench = Bench::new("two-openings");
    support::certify(&bench);
    let (eva, other) = (bench.enter("eva"), bench.enter("eva"));
    only_one_begins(&bench, (eva, (DEVICES, None)), (other, (DEVICES, None)));
}

/// Two that are not the same: neither waits for its turn behind the other one.
#[test]
fn adm_7_1_of_a_restore_and_an_opening_that_are_confirmed_together_one_begins() {
    let bench = Bench::new("restore-and-opening");
    support::certify(&bench);
    let (eva, other) = (bench.enter("eva"), bench.enter("eva"));
    let file = back_up(&bench, &eva);
    assert_eq!(check(&bench, &eva, &file, None)["state"], "ready");
    only_one_begins(&bench, (eva, (RESTORE, order(&file.1))), (other, (DEVICES, None)));
}

//! The order of a rotation, against keys in memory (SEC-5.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod conformance;

use ornis_key_rotation::{Order, Part, SimulatedKeys};
use std::sync::Arc;

/// The parts of a rotation of two keys that can come back and two that cannot.
fn parts(keys: &SimulatedKeys) -> (Vec<Part>, usize) {
    let mut order = Order::new(Some(Arc::new(keys.clone())));
    order.change(keys.key("one"));
    order.change(keys.key("two"));
    order.finish(keys.key("three"));
    order.finish(keys.key("four"));
    order.end()
}

#[test]
fn arc_2_2_the_key_in_memory_passes_the_suite() {
    let keys = SimulatedKeys::default();
    let is_new = |before: &(Vec<u32>, bool), after: &(Vec<u32>, bool)| before.0 != after.0;
    conformance::passes(keys.key("one").as_ref(), &|| keys.values(), &is_new);
}

#[test]
fn sec_5_3_what_cannot_come_back_is_after_everything_that_can_and_before_what_is_forgotten() {
    let (parts, finish_from) = parts(&SimulatedKeys::default());
    let names: Vec<&str> = parts.iter().map(Part::identifier).collect();
    assert_eq!(
        names,
        ["pause", "one", "two", "three", "four", "forget-earlier", "resume"]
    );
    assert_eq!(finish_from, 3);
    let is_only_finished: Vec<bool> = parts.iter().map(Part::is_only_finished).collect();
    assert_eq!(is_only_finished, [false, false, false, true, true, true, true]);
    // The modules know no key until the last one.
    let (last, held) = parts.split_last().expect("parts");
    assert!(last.gives_back() && last.held().is_empty());
    assert!(held.iter().all(|part| part.held() == ["ceyx"] && !part.gives_back()));
}

#[test]
fn bkp_2_11_a_part_that_says_by_itself_how_far_it_came_is_finished_after_a_cut_and_undone_after_a_failure() {
    let keys = SimulatedKeys::default();
    let mut order = Order::new(None);
    order.change(keys.key("waiting"));
    order.finish_from_here();
    order.change(keys.key("seal"));
    order.finish(keys.key("confirm"));
    let (parts, finish_from) = order.end();
    let names: Vec<&str> = parts.iter().map(Part::identifier).collect();
    assert_eq!(names, ["waiting", "seal", "confirm", "forget-earlier"]);
    assert_eq!((finish_from, parts[1].is_only_finished()), (1, false));
}

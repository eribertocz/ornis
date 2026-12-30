//! A task that waits for a person (BKP-5.7): that is no failure, so nothing is undone and its services stay held.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{Disk, SimulatedDisk};
use ornis_record::Actor;
use ornis_task::{HOLD_FILE, JOURNAL_FILE, Parameters, TaskError};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use support::{World, error};

/// A task that a cut never undoes, whose step two fails until the person of `answered` answers, and whose step three `fails`.
fn world(disk: &SimulatedDisk, answered: &Arc<AtomicBool>, fails: bool) -> World {
    let mut world = World::start(Arc::new(disk.clone()), 0);
    let waits = Arc::new(AtomicBool::new(!answered.load(Ordering::SeqCst)));
    world.waits = ("two", waits.clone());
    let answered = answered.clone();
    world.with(move |step, phase, _| {
        waits.store(!answered.load(Ordering::SeqCst), Ordering::SeqCst);
        let is_broken = match (step, phase) {
            ("two", "apply") => waits.load(Ordering::SeqCst),
            ("three", "apply") => fails,
            _ => false,
        };
        if is_broken { Err(error()) } else { Ok(()) }
    })
}

fn unfinished() -> TaskError {
    TaskError::Unfinished {
        assistant: "invented".into(),
    }
}

#[test]
fn bkp_5_7_a_task_waits_for_a_person_with_its_services_held_also_after_a_start() {
    let (disk, answered) = (SimulatedDisk::new(), Arc::new(AtomicBool::new(false)));
    let first = world(&disk, &answered, false);
    let ran = first.engine.run(&first, &first.assistant(), Actor::ORNIS);
    assert_eq!(ran, Err(unfinished()));
    assert_eq!(first.engine.go_on_waiting(&first), Err(unfinished()));
    assert!(first.exists(HOLD_FILE) && first.exists(JOURNAL_FILE));
    assert!(first.recorded().is_empty(), "nothing ended");
    drop(first);
    let second = world(&disk, &answered, false);
    assert_eq!(second.engine.recover(&second), Err(unfinished()));
    assert!(second.exists(HOLD_FILE) && second.exists("one"));
    answered.store(true, Ordering::SeqCst);
    let settled = second
        .engine
        .go_on_waiting(&second)
        .expect("it works")
        .expect("it ended");
    assert!(settled.finished && second.is_done());
    assert!(!second.exists(HOLD_FILE) && !second.exists(JOURNAL_FILE));
}

#[test]
fn bkp_5_7_a_step_that_fails_after_the_person_answered_is_undone_with_all_the_others() {
    let (disk, answered) = (SimulatedDisk::new(), Arc::new(AtomicBool::new(false)));
    let world = world(&disk, &answered, true);
    let ran = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    assert_eq!(ran, Err(unfinished()));
    answered.store(true, Ordering::SeqCst);
    let settled = world.engine.go_on_waiting(&world).expect("it works").expect("it ended");
    assert!(!settled.finished && !world.is_done());
    assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE));
}

#[test]
fn bkp_5_7_what_a_step_learned_is_in_the_journal_from_the_next_step_on() {
    let (disk, answered) = (SimulatedDisk::new(), Arc::new(AtomicBool::new(false)));
    let mut world = world(&disk, &answered, false);
    let learned = |disk: &SimulatedDisk| {
        let journal = disk
            .read(&support::file(JOURNAL_FILE))
            .expect("read")
            .expect("a journal");
        let journal: serde_json::Value = serde_json::from_slice(&journal).expect("JSON");
        journal["parameters"]["names"].as_str().map(str::to_owned)
    };
    let (seen, of_step) = (Arc::new(std::sync::Mutex::new(Vec::new())), disk.clone());
    let (noted, extra) = (seen.clone(), world.extra.clone());
    world.extra = Arc::new(move |step, phase, context| {
        if phase == "apply" {
            noted
                .lock()
                .expect("no panic")
                .push((step.to_owned(), learned(&of_step)));
        }
        extra(step, phase, context)
    });
    world.learned = Parameters::from([("names".to_owned(), "[]".to_owned())]);
    let ran = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    assert_eq!(ran, Err(unfinished()));
    let known = Some("[]".to_owned());
    let expected = [("one".to_owned(), None), ("two".to_owned(), known.clone())];
    assert_eq!(*seen.lock().expect("no panic"), expected);
    // The assistant is built with it after a cut.
    answered.store(true, Ordering::SeqCst);
    world.engine.waiting = ornis_task::Waiting::default();
    let settled = world.engine.recover(&world).expect("it works").expect("it ended");
    assert!(settled.finished && world.is_done());
    let last = seen.lock().expect("no panic").last().cloned();
    assert_eq!(last, Some(("three".to_owned(), known)));
}

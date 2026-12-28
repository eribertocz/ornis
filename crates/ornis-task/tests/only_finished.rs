//! A task with a step that cannot be brought back (SEC-5.3): from it on, a failure makes it wait and never undoes it.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{Fault, SimulatedDisk};
use ornis_record::{Action, Actor};
use ornis_task::{HOLD_FILE, JOURNAL_FILE, TaskError};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use support::{World, error};

/// A task that is undone in its first step, and only finished from its second one on.
fn world(disk: &SimulatedDisk) -> World {
    let mut world = World::start(Arc::new(disk.clone()), 1);
    world.only_finished_from = 1;
    world
}

fn unfinished() -> TaskError {
    TaskError::Unfinished {
        assistant: "invented".into(),
    }
}

#[test]
fn sec_5_3_a_step_that_can_only_be_finished_waits_with_its_services_held_until_it_works() {
    for (failing, phase) in [("two", "apply"), ("two", "verify"), ("three", "apply")] {
        let (disk, left) = (SimulatedDisk::new(), Arc::new(AtomicUsize::new(3)));
        let fails = left.clone();
        let world = world(&disk).with(move |step, now, _| {
            assert_ne!(now, "undo", "nothing is undone");
            let is_it = (step, now) == (failing, phase);
            let is_left = is_it
                && fails
                    .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1))
                    .is_ok();
            if is_left { Err(error()) } else { Ok(()) }
        });
        let ran = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
        assert_eq!(ran, Err(unfinished()));
        assert!(world.exists(HOLD_FILE) && world.exists(JOURNAL_FILE));
        // The look of the next minute, and another task: neither begins before this one ends.
        assert_eq!(world.engine.go_on_waiting(&world), Err(unfinished()));
        let other = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
        assert_eq!(other, Err(unfinished()));
        let settled = world.engine.go_on_waiting(&world).expect("it works").expect("it ended");
        assert!(settled.finished && world.is_done());
        assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE));
        assert_eq!(world.recorded(), [(Action::Backup, "done".to_owned())]);
        assert_eq!(world.engine.go_on_waiting(&world), Ok(None));
    }
}

#[test]
fn sec_5_3_the_steps_before_it_are_undone_as_always() {
    let disk = SimulatedDisk::new();
    let world = world(&disk).with(|step, phase, _| {
        let fails = (step, phase) == ("one", "verify");
        if fails { Err(error()) } else { Ok(()) }
    });
    let ran = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    assert_eq!(ran, Err(TaskError::Undone(error())));
    assert!(!world.is_done() && !world.exists(JOURNAL_FILE));
}

/// The step says that it did nothing: the task is undone, by the program that ran it, by its look of every minute, or by the
/// next start.
#[test]
fn sec_5_3_a_step_that_did_nothing_is_undone_although_it_is_only_finished() {
    let fails = |step: &str, phase: &str, _: &ornis_task::Context<'_>| {
        let fails = (step, phase) == ("two", "apply");
        if fails { Err(error()) } else { Ok(()) }
    };
    for when in ["at once", "later", "at the next start"] {
        let disk = SimulatedDisk::new();
        let mut world = world(&disk).with(fails);
        world.did_nothing = when == "at once";
        let ran = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
        if when == "at once" {
            assert_eq!(ran, Err(TaskError::Undone(error())));
        } else {
            assert_eq!(ran, Err(unfinished()));
            world.did_nothing = true;
        }
        if when == "later" {
            let settled = world.engine.go_on_waiting(&world).expect("undone").expect("it ended");
            assert!(!settled.finished);
        }
        if when == "at the next start" {
            let mut next = World::start(Arc::new(disk.clone()), 1);
            (next.only_finished_from, next.did_nothing) = (1, true);
            let settled = next.engine.recover(&next).expect("undone").expect("it ended");
            assert!(!settled.finished);
        }
        assert!(
            !world.is_done() && !world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE),
            "{when}"
        );
        let outcomes: Vec<String> = world.recorded().into_iter().map(|(_, outcome)| outcome).collect();
        assert_eq!(outcomes, ["undone"], "{when}");
    }
}

/// A step that fails also after the next start waits there too, and the program goes on.
#[test]
fn sec_5_3_and_prc_7_2_a_start_finishes_it_or_waits_again() {
    let disk = SimulatedDisk::new();
    let broken = world(&disk).with(|step, phase, _| {
        let fails = (step, phase) == ("three", "apply");
        if fails { Err(error()) } else { Ok(()) }
    });
    assert_eq!(
        broken.engine.run(&broken, &broken.assistant(), Actor::ORNIS),
        Err(unfinished())
    );
    let again = world(&disk).with(|step, phase, _| {
        let fails = (step, phase) == ("three", "apply");
        if fails { Err(error()) } else { Ok(()) }
    });
    assert_eq!(again.engine.recover(&again), Err(unfinished()));
    assert_eq!(again.engine.go_on_waiting(&again), Err(unfinished()));
    let last = world(&disk);
    assert!(last.engine.recover(&last).expect("recovered").expect("one").finished);
    assert!(last.is_done());
    let outcomes: Vec<String> = last.recorded().into_iter().map(|(_, outcome)| outcome).collect();
    assert_eq!(outcomes, ["finished", "finished"]);
}

/// The disk of the journal fails at every call: what is past the step is finished, by the looks of every minute or by a
/// start, and what is before it is undone.
#[test]
fn sec_5_3_and_arc_4_4_a_disk_that_fails_at_every_call_leaves_the_task_whole_or_undone() {
    let (mut done, mut undone) = (0, 0);
    for fault in [
        Fault::Fail,
        Fault::RefuseAfter(0),
        Fault::FillAfter(10),
        Fault::CutAfter(10),
    ] {
        for call in 0..60 {
            let disk = SimulatedDisk::new();
            let first = world(&disk);
            disk.fault_at(call, fault);
            let ran = first.engine.run(&first, &first.assistant(), Actor::ORNIS);
            disk.work_again();
            disk.make_room();
            let context = format!("{fault:?} at the call {call}: {ran:?}");
            let last = if matches!(fault, Fault::CutAfter(_)) {
                disk.start_again();
                let last = world(&disk);
                last.engine.recover(&last).expect("recovered");
                last
            } else {
                first.engine.go_on_waiting(&first).expect("it works");
                first
            };
            assert!(!last.exists(HOLD_FILE) && !last.exists(JOURNAL_FILE), "{context}");
            if last.is_done() {
                done += 1;
            } else {
                undone += 1;
            }
        }
    }
    assert!(done > 0 && undone > 0);
}

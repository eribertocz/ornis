//! The room of the reserve, and a task that lacks it too (PRC-8.5).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{Disk, DiskError, Fault, SimulatedDisk};
use ornis_random::{CountingRandomness, FailingRandomness};
use ornis_record::{Action, Actor};
use ornis_task::{Failure, HOLD_FILE, JOURNAL_FILE, RESERVE_BYTES, RESERVE_FILE, TaskError};
use std::sync::Arc;
use support::{STEPS, World, error, file, write};

fn world(disk: &SimulatedDisk, finish_from: usize) -> World {
    World::start(Arc::new(disk.clone()), finish_from)
}

/// The steps that left something, by their positions.
fn left(world: &World) -> Vec<usize> {
    let positions = 0..STEPS.len();
    positions.filter(|position| world.exists(STEPS[*position])).collect()
}

/// Every step is undone and the services work, or those that a step touched stay held.
fn check_waiting(world: &World, context: &str) {
    let left = left(world);
    // `one` touches no service.
    let touched = left.iter().any(|position| *position > 0);
    assert!(!touched || world.exists(HOLD_FILE), "{context}: {left:?}");
    assert!(!left.is_empty() || !world.exists(HOLD_FILE), "{context}: still held");
}

/// Run a task on a disk that fills up at its call `call`, where another program takes the room of
/// the reserve, and whether the task was done; `None` when it met no fault.
fn robbed(disk: &SimulatedDisk, finish_from: usize, call: usize, bytes: usize) -> Option<(World, bool)> {
    let context = format!("finish from {finish_from}, call {call}, byte {bytes}");
    let world = world(disk, finish_from);
    disk.fault_at(call, Fault::TakeAfter(bytes));
    let result = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    if disk.calls() <= call {
        return None;
    }
    if result.is_ok() {
        assert_eq!(left(&world).len(), STEPS.len(), "{context}");
        return Some((world, true));
    }
    check_waiting(&world, &context);
    // No other task begins, and going on without room changes nothing for the worse.
    let next = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    let refused = matches!(next, Err(TaskError::Refused(_) | TaskError::Unsettled { .. }));
    assert!(refused, "{context}: {next:?}");
    let _waits = world.engine.go_on_waiting(&world);
    check_waiting(&world, &context);
    Some((world, false))
}

#[test]
fn prc_8_5_case_18c_a_task_whose_reserve_was_taken_ends_with_no_restart() {
    let undone = (Action::Backup, "undone".to_owned());
    let done = (Action::Backup, "done".to_owned());
    let mut waited = 0;
    for finish_from in [0, 2, STEPS.len()] {
        for bytes in [0, 1, usize::MAX] {
            for call in 0.. {
                let context = format!("finish from {finish_from}, call {call}, byte {bytes}");
                let disk = SimulatedDisk::new();
                let Some((world, was_done)) = robbed(&disk, finish_from, call, bytes) else {
                    break;
                };
                let began = world.exists(JOURNAL_FILE) || !world.recorded().is_empty();
                waited += usize::from(world.exists(JOURNAL_FILE));
                disk.make_room();
                world.engine.go_on_waiting(&world).expect("there is room");
                assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE), "{context}");
                let first = if was_done { &done } else { &undone };
                let mut expected = vec![first.clone(); usize::from(began)];
                assert_eq!(world.recorded(), expected, "{context}");
                assert_eq!(left(&world).is_empty(), !was_done, "{context}");

                // The same without the look of the program: the next task ends it first.
                let disk = SimulatedDisk::new();
                let (world, _) = robbed(&disk, finish_from, call, bytes).expect("the same fault");
                disk.make_room();
                let next = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
                assert!(next.is_ok(), "{context}: {next:?}");
                expected.push(done.clone());
                assert_eq!(world.recorded(), expected, "{context}");
                assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE), "{context}");
            }
        }
    }
    assert!(waited > 0);
}

#[test]
fn prc_8_5_what_was_undone_is_not_undone_again_once_its_services_work() {
    let disk = SimulatedDisk::new();
    let inside = disk.clone();
    // The disk fills up while `three` is verified: every step is undone, and no file can say it.
    let world = world(&disk, STEPS.len()).with(move |step, phase, _| {
        if (step, phase) == ("three", "verify") {
            inside.fault_at(0, Fault::TakeAfter(0));
            return Err(error());
        }
        Ok(())
    });
    let failed = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    assert_eq!(failed, Err(TaskError::Undone(error())));
    assert!(world.exists(JOURNAL_FILE) && !world.exists(HOLD_FILE));
    disk.make_room();
    // A service that works again writes where the step did.
    write(&disk, "two", "of the service");
    let settled = world.engine.go_on_waiting(&world).expect("room").expect("a task");
    assert!(!settled.finished && world.exists("two") && !world.exists(JOURNAL_FILE));
    assert_eq!(world.engine.go_on_waiting(&world), Ok(None));
}

#[test]
fn prc_8_5_an_undo_that_a_start_stopped_for_lack_of_room_goes_on_too() {
    let journal = include_str!("../contract/examples/task-1.json");
    let disk = SimulatedDisk::new();
    // A start would finish it from `two` on; no room for it, and none to say that it is undone.
    let world = world(&disk, 0);
    write(&disk, JOURNAL_FILE, journal);
    write(&disk, HOLD_FILE, include_str!("../contract/examples/hold-1.json"));
    write(&disk, "one", "whole");
    disk.fault_at(0, Fault::TakeAfter(0));
    let unsettled = TaskError::Unsettled {
        assistant: "invented".into(),
    };
    assert_eq!(world.engine.recover(&world), Err(unsettled.clone()));
    assert!(world.exists(HOLD_FILE));
    assert_eq!(world.engine.go_on_waiting(&world), Err(unsettled));
    disk.make_room();
    let settled = world.engine.go_on_waiting(&world).expect("room").expect("a task");
    assert!(!settled.finished && left(&world).is_empty() && !world.exists(HOLD_FILE));
    assert_eq!(world.recorded(), [(Action::TaskSettled, "undone".to_owned())]);
}

#[test]
fn prc_8_4_without_a_whole_reserve_no_task_begins() {
    let disk = SimulatedDisk::new();
    let world = world(&disk, STEPS.len());
    let refused = Err(TaskError::Refused(vec![Failure::Disk(DiskError::Full)]));
    // What was written of it is given back: the disk is not kept full by half a reserve.
    disk.fault_at(0, Fault::FillAfter(RESERVE_BYTES / 2));
    assert_eq!(world.engine.run(&world, &world.assistant(), Actor::ORNIS), refused);
    assert_eq!(disk.read(&file(RESERVE_FILE)), Ok(Some(Vec::new())));
    disk.make_room();
    // One that a person or a crash cut short is made whole before the next task.
    write(&disk, RESERVE_FILE, "short");
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    assert!(
        disk.read(&file(RESERVE_FILE))
            .is_ok_and(|read| read.is_some_and(|bytes| bytes.len() == RESERVE_BYTES))
    );
}

#[test]
fn prc_8_5_the_reserve_holds_bytes_that_do_not_compress() {
    let disk = SimulatedDisk::new();
    let mut world = world(&disk, STEPS.len());
    world.engine.randomness = Arc::new(FailingRandomness);
    let failed = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    assert_eq!(failed, Err(TaskError::Randomness));
    assert!(!world.exists(JOURNAL_FILE));
    world.engine.randomness = Arc::new(CountingRandomness::starting_at(7));
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    let reserve = disk.read(&file(RESERVE_FILE)).expect("readable").expect("a reserve");
    assert_eq!(reserve.len(), RESERVE_BYTES);
    let drawn = (0..RESERVE_BYTES).map(|position| (position + 7) as u8);
    assert!(
        reserve.iter().copied().eq(drawn),
        "every byte is of the randomness interface"
    );
}

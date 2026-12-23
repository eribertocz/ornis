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
use std::sync::atomic::{AtomicBool, Ordering};
use support::{STEPS, World, error, file, write};

fn world(disk: &SimulatedDisk, finish_from: usize) -> World {
    World::start(Arc::new(disk.clone()), finish_from)
}

/// The steps that left something, by their positions.
fn left(world: &World) -> Vec<usize> {
    let positions = 0..STEPS.len();
    positions.filter(|position| world.exists(STEPS[*position])).collect()
}

/// Whether the journal on the disk makes a start undo nothing: it says that every step is undone or
/// that none began, or it is no longer there.
fn nothing_to_undo(world: &World) -> bool {
    let journal = world.disk.read(&file(JOURNAL_FILE)).expect("readable");
    let journal = String::from_utf8(journal.unwrap_or_default()).expect("text");
    let says = |phase: &str| journal.contains(&format!("\"phase\":\"{phase}\""));
    journal.is_empty() || says("checking") || says("settling") && journal.contains("\"outcome\":\"undone\"")
}

/// Every step is undone and the services work, or those that a step touched stay held. They work
/// only when no start would undo a step of theirs again.
fn check_waiting(world: &World, context: &str) {
    let left = left(world);
    // `one` touches no service.
    let touched = left.iter().any(|position| *position > 0);
    assert!(!touched || world.exists(HOLD_FILE), "{context}: {left:?}");
    if left.is_empty() {
        check_no_second_undo(world, context);
        assert!(
            !nothing_to_undo(world) || !world.exists(HOLD_FILE),
            "{context}: still held"
        );
    }
}

/// The services work only when no start would undo a step of theirs again.
fn check_no_second_undo(world: &World, context: &str) {
    // `two` is the first that touches a service.
    let done = ["apply", "undo"].map(|phase| format!("step two of the task: {phase}"));
    let touched = world.log.lines().iter().any(|line| done.contains(&line.message));
    let safe = !touched || nothing_to_undo(world);
    assert!(safe || world.exists(HOLD_FILE), "{context}");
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

/// A world whose disk fills up while `three` is verified, where another program takes the room of
/// the reserve: every step is undone, and no file can say it.
fn undone_without_room(disk: &SimulatedDisk) -> World {
    let inside = disk.clone();
    let world = world(disk, STEPS.len()).with(move |step, phase, _| {
        if (step, phase) == ("three", "verify") {
            inside.fault_at(0, Fault::TakeAfter(0));
            return Err(error());
        }
        Ok(())
    });
    let failed = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    let assistant = "invented".into();
    assert_eq!(failed, Err(TaskError::Unsettled { assistant }));
    assert!(left(&world).is_empty());
    world
}

#[test]
fn prc_8_5_the_hold_stays_until_the_journal_says_that_every_step_is_undone() {
    let disk = SimulatedDisk::new();
    let world = undone_without_room(&disk);
    assert!(!nothing_to_undo(&world) && world.exists(HOLD_FILE));
    disk.make_room();
    // What is undone is not undone again: this program remembers it.
    write(&disk, "two", "of another");
    let settled = world.engine.go_on_waiting(&world).expect("room").expect("a task");
    assert!(!settled.finished && world.exists("two"));
    assert!(!world.exists(JOURNAL_FILE) && !world.exists(HOLD_FILE));
    assert_eq!(world.engine.go_on_waiting(&world), Ok(None));
}

#[test]
fn prc_8_5_case_18d_what_a_service_wrote_after_the_undo_is_never_undone() {
    let (mut worked, mut held) = (0, 0);
    for finish_from in [0, 2, STEPS.len()] {
        for call in 0.. {
            // The computer stops at the call `cut` after the last step is undone.
            let mut met = false;
            for (cut, bytes) in (0..12).flat_map(|cut| [(cut, 0), (cut, usize::MAX)]) {
                let context = format!("finish from {finish_from}, call {call}, cut {cut} after {bytes}");
                let disk = SimulatedDisk::new();
                let (inside, reached) = (disk.clone(), Arc::new(AtomicBool::new(false)));
                let undoing = reached.clone();
                let world = world(&disk, finish_from).with(move |step, phase, _| {
                    // The first call after this one deletes the file of the step.
                    if (step, phase) == ("one", "undo") && !undoing.swap(true, Ordering::Relaxed) {
                        inside.fault_at(1 + cut, Fault::CutAfter(bytes));
                    }
                    Ok(())
                });
                disk.fault_at(call, Fault::TakeAfter(0));
                let result = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
                met |= result.is_err();
                let _later = world.engine.go_on_waiting(&world);
                disk.start_again();
                if !reached.load(Ordering::Relaxed) || !left(&world).is_empty() {
                    continue;
                }
                disk.make_room();
                let works = !world.exists(HOLD_FILE);
                if works {
                    write(&disk, "two", "of the service");
                }
                let again = World::start(Arc::new(disk.clone()), finish_from);
                again.engine.recover(&again).expect("recovered");
                assert_eq!(left(&again), vec![1; usize::from(works)], "{context}");
                assert!(!again.exists(HOLD_FILE) && !again.exists(JOURNAL_FILE), "{context}");
                worked += usize::from(works);
                held += usize::from(!works);
            }
            if !met {
                break;
            }
        }
    }
    assert!(worked > 0 && held > 0);
}

#[test]
fn prc_8_5_case_18c_a_step_that_could_not_begin_is_never_undone_over_a_service() {
    let mut worked = 0;
    for finish_from in [0, 2, STEPS.len()] {
        for call in 0.. {
            for restart in [false, true] {
                let context = format!("finish from {finish_from}, call {call}, restart {restart}");
                let disk = SimulatedDisk::new();
                let mut world = world(&disk, finish_from);
                disk.fault_at(call, Fault::TakeAfter(0));
                let result = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
                disk.make_room();
                if result.is_ok() || world.exists(HOLD_FILE) {
                    continue;
                }
                write(&disk, "two", "of the service");
                if restart {
                    disk.start_again();
                    world = World::start(Arc::new(disk.clone()), finish_from);
                    world.engine.recover(&world).expect("recovered");
                } else {
                    world.engine.go_on_waiting(&world).expect("there is room");
                }
                if left(&world).len() == STEPS.len() {
                    // The start finished the task, which did `two` then.
                    continue;
                }
                let kept = disk.read(&file("two")).expect("readable");
                assert_eq!(kept.as_deref(), Some(&b"of the service"[..]), "{context}");
                worked += 1;
            }
            if call > 60 {
                break;
            }
        }
    }
    assert!(worked > 0);
}

/// The failures of a disk other than a lack of room: the call did nothing, or did all and only its
/// confirmation failed; alone, or with every later one.
const OTHER_FAILURES: [Fault; 3] = [Fault::Fail, Fault::RefuseAfter(0), Fault::RefuseAfter(usize::MAX)];

/// Go on as the program does every minute, once the disk works again: neither the journal nor the
/// hold is left, and the record says how the task ended.
fn check_ends_by_itself(disk: &SimulatedDisk, world: &World, context: &str) {
    disk.work_again();
    for _ in 0..2 {
        let _goes_on = world.engine.go_on_waiting(world);
    }
    let files = [HOLD_FILE, JOURNAL_FILE].map(|name| world.exists(name));
    assert_eq!(files, [false; 2], "{context}: the hold and the journal");
    let done = world.is_done();
    let recorded = world.recorded();
    let outcomes: Vec<_> = recorded.iter().map(|(_, outcome)| outcome == "undone").collect();
    assert!(outcomes.iter().all(|undone| *undone != done), "{context}: {recorded:?}");
    let count = recorded.iter().filter(|(action, _)| *action == Action::Backup).count();
    assert!(count <= 1, "{context}: {recorded:?}");
}

#[test]
fn prc_8_5_case_18e_one_other_failure_while_it_goes_on_never_stops_it() {
    let mut met = 0;
    for finish_from in [0, 2, STEPS.len()] {
        for call in 0.. {
            let disk = SimulatedDisk::new();
            if robbed(&disk, finish_from, call, 0).is_none() {
                break;
            }
            for fault in OTHER_FAILURES {
                for point in 0.. {
                    let context = format!("finish from {finish_from}, call {call}, {fault:?} at {point}");
                    let disk = SimulatedDisk::new();
                    let (world, _) = robbed(&disk, finish_from, call, 0).expect("the same fault");
                    disk.make_room();
                    let before = disk.calls();
                    disk.fault_at(point, fault);
                    let _tried = world.engine.go_on_waiting(&world);
                    let came = disk.calls() > before + point;
                    if !came {
                        break;
                    }
                    met += 1;
                    if left(&world).is_empty() {
                        check_no_second_undo(&world, &context);
                    }
                    check_ends_by_itself(&disk, &world, &context);
                }
            }
        }
    }
    assert!(met > 0);
}

#[test]
fn prc_8_5_a_task_that_any_failure_of_the_disk_stopped_ends_by_itself() {
    for finish_from in [0, 2, STEPS.len()] {
        for fails in [false, true] {
            for fault in OTHER_FAILURES {
                for call in 0.. {
                    let context = format!("finish from {finish_from}, fails {fails}, {fault:?} at {call}");
                    let disk = SimulatedDisk::new();
                    let world = world(&disk, finish_from).with(move |step, phase, _| {
                        let failing = fails && (step, phase) == ("three", "verify");
                        if failing { Err(error()) } else { Ok(()) }
                    });
                    disk.fault_at(call, fault);
                    let _result = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
                    if disk.calls() <= call {
                        break;
                    }
                    check_ends_by_itself(&disk, &world, &context);
                }
            }
        }
    }
}

#[test]
fn prc_8_5_a_hold_without_its_journal_is_removed_by_itself() {
    let hold = include_str!("../contract/examples/hold-1.json");
    let disk = SimulatedDisk::new();
    let first = world(&disk, 0);
    write(&disk, HOLD_FILE, hold);
    // The start cannot remove it, nor the first look.
    disk.fault_at(0, Fault::RefuseAfter(0));
    assert!(first.engine.recover(&first).is_err() && first.engine.go_on_waiting(&first).is_err());
    assert!(first.exists(HOLD_FILE));
    disk.work_again();
    assert_eq!(first.engine.go_on_waiting(&first), Ok(None));
    assert!(!first.exists(HOLD_FILE));

    // The same when the journal of a task that waits is already gone.
    let disk = SimulatedDisk::new();
    let world = undone_without_room(&disk);
    disk.make_room();
    disk.remove(&file(JOURNAL_FILE)).expect("removed");
    disk.fault_at(0, Fault::Fail);
    assert!(world.engine.go_on_waiting(&world).is_err() && world.exists(HOLD_FILE));
    assert_eq!(world.engine.go_on_waiting(&world), Ok(None));
    assert!(!world.exists(HOLD_FILE));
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

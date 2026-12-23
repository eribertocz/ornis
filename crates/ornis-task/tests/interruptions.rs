//! An assistant interrupted at every write and run against every fault (ARC-2.3, ARC-4.4,
//! PRC-7.2, PRC-8.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{DiskError, Fault, SimulatedDisk};
use ornis_record::{Action, Actor};
use ornis_task::{Failure, HOLD_FILE, JOURNAL_FILE, Settled, TaskError};
use std::sync::Arc;
use std::time::Duration;
use support::{STEPS, World, write};

fn world(disk: &SimulatedDisk, finish_from: usize) -> World {
    World::start(Arc::new(disk.clone()), finish_from)
}

/// The number of calls of a task that nothing interrupts.
fn calls_of_a_task() -> usize {
    let disk = SimulatedDisk::new();
    let world = world(&disk, STEPS.len());
    world.engine.run(&world.assistant(), Actor::ORNIS).expect("done");
    disk.calls()
}

/// Start the program again after a power cut and check that the task is settled.
fn check_settled(disk: &SimulatedDisk, finish_from: usize, context: &str) -> Option<Settled> {
    disk.start_again();
    let world = world(disk, finish_from);
    let settled = world.engine.recover(&world).expect("recovered");
    let done = world.is_done();
    assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE), "{context}");
    let recorded = world.recorded();
    let count = |action| recorded.iter().filter(|(other, _)| *other == action).count();
    assert_eq!(count(Action::Backup), usize::from(done), "{context}: {recorded:?}");
    assert!(count(Action::TaskSettled) <= 1, "{context}: {recorded:?}");
    if let Some(settled) = &settled {
        let outcome = if done { "finished" } else { "undone" };
        assert_eq!(settled.finished, done, "{context}");
        assert_eq!(
            recorded.last(),
            Some(&(Action::TaskSettled, outcome.to_owned())),
            "{context}"
        );
    }
    assert_eq!(world.engine.recover(&world), Ok(None), "{context}");
    settled
}

#[test]
fn arc_2_3_case_5_a_power_cut_at_every_write_is_finished_or_undone_at_the_next_start() {
    let mut finished = 0;
    let mut undone = 0;
    for finish_from in [0, 2, STEPS.len()] {
        for call in 0..calls_of_a_task() {
            for bytes in [0, 1, 40, usize::MAX] {
                let context = format!("finish from {finish_from}, call {call}, byte {bytes}");
                let disk = SimulatedDisk::new();
                let first = world(&disk, finish_from);
                disk.fault_at(call, Fault::CutAfter(bytes));
                let _cut = first.engine.run(&first.assistant(), Actor::ORNIS);
                match check_settled(&disk, finish_from, &context) {
                    Some(settled) if settled.finished => finished += 1,
                    Some(_) => undone += 1,
                    None => {}
                }
            }
        }
    }
    assert!(finished > 0 && undone > 0);
}

#[test]
fn prc_7_2_case_10_a_second_power_cut_during_the_recovery_is_settled_too() {
    for finish_from in [0, STEPS.len()] {
        for call in (0..calls_of_a_task()).step_by(3) {
            for second in 0.. {
                let context = format!("finish from {finish_from}, calls {call} and {second}");
                let disk = SimulatedDisk::new();
                let first = world(&disk, finish_from);
                disk.fault_at(call, Fault::CutAfter(1));
                let _cut = first.engine.run(&first.assistant(), Actor::ORNIS);
                disk.start_again();
                let again = world(&disk, finish_from);
                disk.fault_at(second, Fault::CutAfter(1));
                let whole = again.engine.recover(&again).is_ok();
                check_settled(&disk, finish_from, &context);
                if whole {
                    break;
                }
            }
        }
    }
}

#[test]
fn prc_8_3_case_18_a_disk_that_fills_up_undoes_the_task_and_the_services_start_again() {
    let mut undone = 0;
    for finish_from in [0, STEPS.len()] {
        for call in 0..calls_of_a_task() {
            for bytes in [0, 1, usize::MAX] {
                let context = format!("finish from {finish_from}, call {call}, byte {bytes}");
                let disk = SimulatedDisk::new();
                let world = world(&disk, finish_from);
                disk.fault_at(call, Fault::FillAfter(bytes));
                let result = world.engine.run(&world.assistant(), Actor::ORNIS);
                match &result {
                    Ok(_) => assert!(world.is_done(), "{context}"),
                    Err(TaskError::Undone(failure)) => {
                        assert_eq!(*failure, Failure::Disk(DiskError::Full), "{context}");
                        undone += 1;
                    }
                    Err(TaskError::Disk(DiskError::Full)) => {}
                    // The journal says that an interruption is finished: the next start does it.
                    Err(TaskError::Unsettled { .. }) => assert_eq!(finish_from, 0, "{context}"),
                    Err(other) => unreachable!("{context}: {other:?}"),
                }
                let unsettled = matches!(result, Err(TaskError::Unsettled { .. }));
                assert!(unsettled || !world.exists(HOLD_FILE), "{context}");
                assert!(unsettled || world.is_done() == result.is_ok(), "{context}");
                disk.make_room();
                world.engine.recover(&world).expect("recovered");
                assert_eq!(world.is_done(), result.is_ok() || unsettled, "{context}");
                world
                    .engine
                    .run(&world.assistant(), Actor::ORNIS)
                    .expect("the next one runs");
            }
        }
    }
    assert!(undone > 0);
}

#[test]
fn arc_4_4_a_call_that_fails_once_or_waits_never_leaves_a_mix() {
    for finish_from in [0, STEPS.len()] {
        for call in 0..calls_of_a_task() {
            let disk = SimulatedDisk::new();
            let failing = world(&disk, finish_from);
            disk.fault_at(call, Fault::Fail);
            let result = failing.engine.run(&failing.assistant(), Actor::ORNIS);
            if !matches!(result, Err(TaskError::Unsettled { .. })) {
                assert_eq!(failing.is_done(), result.is_ok(), "call {call}");
            }
            failing.engine.recover(&failing).expect("recovered");
            failing.is_done();
            assert!(
                !failing.exists(HOLD_FILE) && !failing.exists(JOURNAL_FILE),
                "call {call}"
            );

            let disk = SimulatedDisk::new();
            let waiting = world(&disk, finish_from);
            disk.fault_at(call, Fault::Delay(Duration::from_millis(1)));
            waiting.engine.run(&waiting.assistant(), Actor::ORNIS).expect("done");
            assert!(waiting.is_done());
        }
    }
}

#[test]
fn prc_7_2_a_journal_that_no_assistant_knows_keeps_the_hold() {
    let journal = include_str!("../contract/examples/task-1.json").replace("invented", "unknown");
    for (content, assistant) in [
        (journal.as_str(), Some("unknown".to_owned())),
        ("{\"version\":2}", None),
    ] {
        let disk = SimulatedDisk::new();
        let world = world(&disk, 0);
        write(&disk, JOURNAL_FILE, content);
        write(&disk, HOLD_FILE, include_str!("../contract/examples/hold-1.json"));
        let unsettled = TaskError::Unsettled { assistant };
        assert_eq!(world.engine.recover(&world), Err(unsettled.clone()));
        assert_eq!(world.engine.run(&world.assistant(), Actor::ORNIS), Err(unsettled));
        assert!(world.exists(HOLD_FILE) && world.exists(JOURNAL_FILE));
    }
}

#[test]
fn arc_2_5_case_7_the_journal_of_every_version_is_settled() {
    let disk = SimulatedDisk::new();
    let world = world(&disk, STEPS.len());
    write(&disk, JOURNAL_FILE, include_str!("../contract/examples/task-1.json"));
    write(&disk, HOLD_FILE, include_str!("../contract/examples/hold-1.json"));
    let settled = world.engine.recover(&world).expect("recovered").expect("a task");
    assert_eq!((settled.assistant.as_str(), settled.finished), ("invented", false));
    assert_eq!(settled.task.to_string(), "000102030405060708090a0b0c0d0e0f");
    assert_eq!(world.recorded(), [(Action::TaskSettled, "undone".into())]);
}

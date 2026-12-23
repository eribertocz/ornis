//! Two faults in one task: a failure of the disk and a power cut, in either order (PRC-7.2,
//! PRC-8.5).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/faults.rs"]
mod faults;
mod support;

use faults::TwoFaults;
use ornis_durable::{Disk, Fault, SimulatedDisk};
use ornis_record::{Action, Actor};
use ornis_task::{HOLD_FILE, JOURNAL_FILE};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use support::{STEPS, World, error, file, write};

const OF_THE_SERVICE: &str = "of the service";

/// Undo a task whose every step touches a service, on a disk that fails at `call` and then loses
/// its power `cut` calls later; the service of `one` writes if it can start, and the computer
/// starts again. `None` when the second fault never came.
fn cut_after_a_failure(call: usize, cut: usize, bytes: usize) -> Option<bool> {
    let context = format!("failure at {call}, cut {cut} later after {bytes}");
    let disk = SimulatedDisk::new();
    disk.fault_at(call, Fault::Fail);
    let both = Arc::new(TwoFaults {
        disk: disk.clone(),
        first: call,
        second: cut,
        fault: Fault::CutAfter(bytes),
        met: AtomicBool::new(false),
    });
    let world = World::start(both.clone(), STEPS.len()).touching_all();
    let world = world.with(|step, phase, _| {
        let fails = (step, phase) == ("three", "verify");
        if fails { Err(error()) } else { Ok(()) }
    });
    let _undone = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    let _later = world.engine.go_on_waiting(&world);
    if !both.met.load(Ordering::Relaxed) || disk.calls() <= call + 1 + cut {
        return None;
    }
    disk.start_again();
    let absent = !world.exists("one");
    let works = !world.exists(HOLD_FILE);
    if absent && works {
        write(&disk, "one", OF_THE_SERVICE);
    }
    let again = World::start(Arc::new(disk.clone()), STEPS.len()).touching_all();
    again.engine.recover(&again).expect("recovered");
    assert!(!again.exists(HOLD_FILE) && !again.exists(JOURNAL_FILE), "{context}");
    let kept = disk.read(&file("one")).expect("readable");
    if absent && works {
        assert_eq!(kept.as_deref(), Some(OF_THE_SERVICE.as_bytes()), "{context}");
    } else {
        assert!(kept.is_none(), "{context}");
    }
    Some(absent && works)
}

#[test]
fn prc_8_5_case_18d_one_failure_and_then_a_cut_never_undo_a_first_step_twice() {
    let (mut worked, mut held) = (0, 0);
    // More calls than the task and its undo make: a failure that never comes brings no cut.
    for call in 0..80 {
        for bytes in [0, usize::MAX] {
            for cut in 0.. {
                let Some(works) = cut_after_a_failure(call, cut, bytes) else {
                    break;
                };
                worked += usize::from(works);
                held += usize::from(!works);
            }
        }
    }
    assert!(worked > 0 && held > 0);
}

/// Cut the power at `call` of a task, then recover on a disk that fails once at the call `failure`:
/// the task is wholly done or wholly undone. Whether the failure came.
fn failure_after_a_cut(finish_from: usize, (call, bytes): (usize, usize), failure: usize) -> bool {
    let context = format!("finish from {finish_from}, cut {call} after {bytes}, failure {failure}");
    let disk = SimulatedDisk::new();
    let first = World::start(Arc::new(disk.clone()), finish_from);
    disk.fault_at(call, Fault::CutAfter(bytes));
    let _cut = first.engine.run(&first, &first.assistant(), Actor::ORNIS);
    disk.start_again();
    let again = World::start(Arc::new(disk.clone()), finish_from);
    let before = disk.calls();
    disk.fault_at(failure, Fault::Fail);
    let _recovered = again.engine.recover(&again);
    let came = disk.calls() > before + failure;
    // The program goes on by itself; what it leaves is for the next start.
    for _ in 0..2 {
        let _goes_on = again.engine.go_on_waiting(&again);
    }
    disk.start_again();
    let last = World::start(Arc::new(disk), finish_from);
    last.engine.recover(&last).expect("recovered");
    assert!(!last.exists(HOLD_FILE) && !last.exists(JOURNAL_FILE), "{context}");
    let done = last.is_done();
    let recorded = last.recorded();
    let as_done = |(action, outcome): &(Action, String)| *action == Action::Backup && outcome != "undone";
    assert_eq!(recorded.iter().any(as_done), done, "{context}: {recorded:?}");
    came
}

#[test]
fn prc_7_2_and_prc_8_5_a_cut_during_a_step_and_one_failure_of_the_recovery_never_leave_a_mix() {
    let calls = {
        let disk = SimulatedDisk::new();
        let world = World::start(Arc::new(disk.clone()), STEPS.len());
        world
            .engine
            .run(&world, &world.assistant(), Actor::ORNIS)
            .expect("done");
        disk.calls()
    };
    let mut met = 0;
    for finish_from in [0, 1, 2, STEPS.len()] {
        for call in 0..calls {
            for bytes in [0, 1, usize::MAX] {
                let came = |failure: &usize| failure_after_a_cut(finish_from, (call, bytes), *failure);
                met += (0..).take_while(came).count();
            }
        }
    }
    assert!(met > 0);
}

//! A backup interrupted and broken at every call of every door (ARC-2.3, ARC-4.4): the new one is whole and known, or there
//! is nothing of it.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/backups.rs"]
mod support;

use ornis::backup::UNFINISHED;
use ornis::network::Change;
use ornis_durable::Fault;
use ornis_notices::Cause;
use ornis_record::Actor;
use ornis_services::SystemFault;
use serde_json::json;
use support::{DAY, FIRST, World, every_form, read};

/// What has to be true after any interruption or failure, once `ornis` started again and the computer works: the new backup
/// is whole and known, or there is nothing of it; the earlier one stays; and the services run.
fn is_settled(world: &World, context: &str) -> bool {
    let is_cut = context.starts_with("cut") || world.power.is_off();
    world.power.start_again();
    world.state.start_again();
    if is_cut {
        // What the hold keeps from starting with the computer starts all the same in the end.
        world.restart_the_computer();
    }
    world.disk.start_again();
    world.disk.make_room();
    world.state.make_room();
    world.computer().fails_at = None;
    let (backups, engine) = (world.backups_keeping(1, 0), world.engine());
    if let Some(settled) = engine.recover(&backups).expect("recovered") {
        // One that a cut ended is told, and in the list (BKP-1.6).
        let told = backups.told_of_settled(&settled);
        assert_eq!(
            told == [Change::Happened(Cause::BackupFailed)],
            !settled.finished,
            "{context}: {told:?}"
        );
        let last = world.kept()["backups"].as_array().and_then(|all| all.last().cloned());
        assert_eq!(
            last.expect("one")["outcome"] == "failed",
            !settled.finished,
            "{context}"
        );
    }
    backups.doors.start_paused();
    backups.doors.clear_what_stayed();
    for name in ["hold.json", "task.json"] {
        assert!(read(&world.state, name).is_none(), "{context}: {name}");
    }
    assert_eq!(world.stopped(), Vec::<String>::new(), "{context}");
    assert_eq!(world.kept()["paused"], json!([]), "{context}");
    assert!(world.computer().exchange.is_empty(), "{context}");
    let files = world.files();
    let known = backups.doors.kept.now();
    let last = known.last_good().expect("a good one").file().expect("a name");
    assert!(files.contains(&last.as_str().to_owned()), "{context}: {files:?}");
    assert_eq!(backups.test(None), Ok(()), "{context}");
    // Only a disk that failed keeps the beginning of one, until the next: then there is one backup and nothing else.
    let is_left = files.contains(&UNFINISHED.to_owned());
    assert!(!is_left || context.contains("folder"), "{context}: {files:?}");
    world.clock.advance(DAY);
    backups.make(&engine, Actor::ORNIS).expect("the next one");
    assert_eq!(world.files().len(), 1, "{context}: {:?}", world.files());
    last.as_str() != FIRST
}

/// The world of the interruptions: a good backup of yesterday, and the one of today to make.
fn on_the_second_day(test: &str) -> World {
    let world = every_form(test);
    world
        .backups_keeping(1, 0)
        .make(&world.engine(), Actor::ORNIS)
        .expect("made");
    world.clock.advance(DAY);
    world.computer().calls = 0;
    world
}

/// Break something of each world before it makes its backup, at the call that `at` counts, until nothing breaks any more.
fn at_every_call(test: &str, breaks: impl Fn(&World, usize)) -> (usize, usize) {
    let (mut whole, mut undone) = (0, 0);
    for call in 0..400 {
        let world = on_the_second_day(test);
        breaks(&world, call);
        let made = world.backups_keeping(1, 0).make(&world.engine(), Actor::ORNIS);
        let is_new = is_settled(&world, &format!("{test}, the call {call}: {made:?}"));
        if is_new {
            whole += 1
        } else {
            undone += 1
        }
        if made.is_ok() && undone > 0 && whole > 3 {
            return (whole, undone);
        }
    }
    unreachable!("{test} never ends")
}

#[test]
fn arc_2_3_case_5_a_power_cut_at_every_write_of_the_state_is_finished_or_undone() {
    for bytes in [0, 10, usize::MAX] {
        let (_, undone) = at_every_call("cut-state", |world, call| {
            world.state.fault_at(call, Fault::CutAfter(bytes));
        });
        assert!(undone > 5, "{undone}");
    }
}

#[test]
fn arc_2_3_case_5_a_power_cut_at_every_write_of_the_folder_is_finished_or_undone() {
    for bytes in [0, 10, usize::MAX] {
        at_every_call("cut-folder", |world, call| {
            world.disk.fault_at(call, Fault::CutAfter(bytes));
        });
    }
}

#[test]
fn arc_4_4_every_door_that_fails_once_leaves_a_whole_backup_or_none() {
    at_every_call("fail-state", |world, call| world.state.fault_at(call, Fault::Fail));
    at_every_call("fail-folder", |world, call| world.disk.fault_at(call, Fault::Fail));
    at_every_call("fill-state", |world, call| {
        world.state.fault_at(call, Fault::FillAfter(10))
    });
    at_every_call("fill-folder", |world, call| {
        world.disk.fault_at(call, Fault::FillAfter(10))
    });
    at_every_call("helper", |world, call| world.computer().fails_at = Some(call));
    for fault in [
        SystemFault::Fail,
        SystemFault::FailAfter,
        SystemFault::CutBefore,
        SystemFault::CutAfter,
    ] {
        at_every_call("services", |world, call| world.power.fault_at(call, fault));
    }
}

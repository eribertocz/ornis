//! An assistant interrupted at every write and run against every fault (ARC-2.3, ARC-4.4,
//! PRC-7.2, PRC-8.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{Disk, DiskError, Fault, SimulatedDisk};
use ornis_record::{Action, Actor};
use ornis_task::{Assistant, Assistants, Failure, Parameters, Settled, TaskError};
use ornis_task::{HOLD_FILE, JOURNAL_FILE, RESERVE_BYTES, RESERVE_FILE};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{STEPS, World, error, file, write};

fn world(disk: &SimulatedDisk, finish_from: usize) -> World {
    World::start(Arc::new(disk.clone()), finish_from)
}

/// The number of calls of a task that nothing interrupts.
fn calls_of_a_task() -> usize {
    let disk = SimulatedDisk::new();
    let world = world(&disk, STEPS.len());
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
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
                let _cut = first.engine.run(&first, &first.assistant(), Actor::ORNIS);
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
                let _cut = first.engine.run(&first, &first.assistant(), Actor::ORNIS);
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
fn prc_8_3_case_18_and_prc_8_4_case_18b_a_full_disk_undoes_the_task_and_the_next_one_runs() {
    let mut undone = 0;
    for finish_from in [0, STEPS.len()] {
        for call in 0..calls_of_a_task() {
            for bytes in [0, 1, usize::MAX] {
                let context = format!("finish from {finish_from}, call {call}, byte {bytes}");
                let disk = SimulatedDisk::new();
                let world = world(&disk, finish_from);
                disk.fault_at(call, Fault::FillAfter(bytes));
                let result = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
                let full = || vec![Failure::Disk(DiskError::Full)];
                let recorded = match &result {
                    Ok(_) => vec![(Action::Backup, "done".to_owned())],
                    Err(TaskError::Undone(failure)) => {
                        assert_eq!(*failure, full()[0], "{context}");
                        undone += 1;
                        vec![(Action::Backup, "undone".to_owned())]
                    }
                    Err(TaskError::Refused(unmet)) => {
                        assert_eq!(*unmet, full(), "{context}");
                        vec![]
                    }
                    Err(other) => unreachable!("{context}: {other:?}"),
                };
                assert_eq!(world.recorded(), recorded, "{context}");
                assert_eq!(world.is_done(), result.is_ok(), "{context}");
                assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE), "{context}");
                disk.make_room();
                world
                    .engine
                    .run(&world, &world.assistant(), Actor::ORNIS)
                    .expect("the next one runs with no restart");
                assert!(reserve_is_whole(&disk), "{context}");
            }
        }
    }
    assert!(undone > 0);
}

fn reserve_is_whole(disk: &SimulatedDisk) -> bool {
    let reserve = disk.read(&file(RESERVE_FILE)).expect("readable");
    reserve.is_some_and(|bytes| bytes.len() == RESERVE_BYTES)
}

/// Run the task on a state folder that meets `fault` at its call `call`, whose steps work on
/// another disk and fail at the last one when `fails`; then start again. Whether the fault came.
fn settled_after(call: usize, fault: Fault, finish_from: usize, fails: bool) -> bool {
    let context = format!("{fault:?} at {call}, finish from {finish_from}, fails {fails}");
    let (state, work) = (SimulatedDisk::new(), SimulatedDisk::new());
    let first = world(&state, finish_from).working_on(Arc::new(work.clone()));
    let first = first.with(move |step, phase, _| {
        let failing = fails && step == "three" && phase == "verify";
        if failing { Err(error()) } else { Ok(()) }
    });
    state.fault_at(call, fault);
    let result = first.engine.run(&first, &first.assistant(), Actor::ORNIS);
    let unsettled = matches!(result, Err(TaskError::Unsettled { .. }));
    assert!(unsettled || first.is_done() == result.is_ok(), "{context}: {result:?}");
    let came = state.calls() > call;
    state.start_again();

    let again = world(&state, finish_from).working_on(Arc::new(work));
    let settled = again.engine.recover(&again).expect("recovered");
    let done = again.is_done();
    assert!(!again.exists(HOLD_FILE) && !again.exists(JOURNAL_FILE), "{context}");
    let recorded = again.recorded();
    let as_done = |(action, outcome): &(Action, String)| *action == Action::Backup && outcome != "undone";
    assert_eq!(recorded.iter().any(as_done), done, "{context}: {recorded:?}");
    let said = recorded
        .last()
        .is_some_and(|(_, outcome)| (outcome != "undone") == done);
    assert!(said || !done && settled.is_none(), "{context}: {recorded:?}");
    came
}

#[test]
fn prc_7_7_case_17b_a_state_folder_that_refuses_every_write_never_leaves_a_mix() {
    for finish_from in [0, 2, STEPS.len()] {
        for fails in [false, true] {
            // The refused call did nothing, or did all and only its confirmation failed; and one
            // whose files cannot even be read again.
            for fault in [
                Fault::RefuseAfter(0),
                Fault::RefuseAfter(usize::MAX),
                Fault::CutAfter(0),
                Fault::CutAfter(usize::MAX),
            ] {
                let came = |call: &usize| settled_after(*call, fault, finish_from, fails);
                assert!((0..).take_while(came).count() > 10);
            }
        }
    }
}

/// The invented assistant with other steps, those of these positions.
struct Other(World, &'static [usize]);

impl Assistants for Other {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let mut assistant = self.0.build(identifier, parameters)?;
        let mut steps: Vec<_> = assistant.steps.into_iter().map(Some).collect();
        let kept = self.1.iter().filter_map(|position| steps[*position].take());
        assistant.steps = kept.collect();
        Some(assistant)
    }
}

#[test]
fn prc_7_10_case_17c_a_journal_of_a_version_with_other_steps() {
    let journal = include_str!("../contract/examples/task-1.json");
    let hold = include_str!("../contract/examples/hold-1.json");
    let all = "[\"one\",\"two\",\"three\"]";
    let one_more = "[\"extra\",\"one\",\"two\",\"three\"]";
    let unsettled = Err(TaskError::Unsettled {
        assistant: "invented".into(),
    });
    for (steps, positions) in [
        // Without the first step, without a later one, in another order.
        (all, &[1, 2][..]),
        (all, &[0, 1]),
        (all, &[1, 0, 2]),
        // The version before had one step more, or two with the same name.
        (one_more, &[0, 1, 2]),
        ("[\"one\",\"two\",\"two\"]", &[0, 1, 2]),
    ] {
        for finish_from in [0, STEPS.len()] {
            for phase in ["applying", "undoing"] {
                let disk = SimulatedDisk::new();
                let other = Other(world(&disk, finish_from), positions);
                let journal = journal.replace(all, steps).replace("applying", phase);
                write(&disk, JOURNAL_FILE, &journal);
                write(&disk, HOLD_FILE, hold);
                write(&disk, "one", "whole");
                write(&disk, "two", "half");
                let before = disk.files();
                assert_eq!(other.0.engine.recover(&other), unsettled, "{steps} {positions:?}");
                assert_eq!(
                    disk.files().map(|files| files.len()),
                    before.map(|files| files.len() + 1)
                );
                assert_eq!(disk.read(&file("two")), Ok(Some(b"half".to_vec())));
                assert_eq!(disk.read(&file(JOURNAL_FILE)), Ok(Some(journal.into_bytes())));
                assert!(other.0.exists(HOLD_FILE) && other.0.recorded().is_empty());
            }
        }
    }
}

#[test]
fn prc_7_10_case_17i_an_assistant_with_a_repeated_step_is_refused_and_writes_nothing() {
    let disk = SimulatedDisk::new();
    let world = world(&disk, STEPS.len());
    let mut assistant = world.assistant();
    assistant.steps.push(world.assistant().steps.remove(0));
    let refused = world.engine.run(&world, &assistant, Actor::ORNIS);
    assert_eq!(refused, Err(TaskError::Repeated("one")));
    assert_eq!((disk.calls(), disk.files()), (0, Ok(vec![])));
}

#[test]
fn prc_7_3_case_17d_a_step_is_undone_only_while_its_services_are_held() {
    let disk = SimulatedDisk::new();
    let held = Arc::new(Mutex::new(Vec::new()));
    let (kept, inside) = (held.clone(), disk.clone());
    let world = world(&disk, STEPS.len()).with(move |step, phase, _| {
        if phase == "undo" {
            let hold = inside.read(&file(HOLD_FILE)).expect("readable");
            kept.lock().expect("no panic").push((step.to_owned(), hold.is_some()));
        }
        Ok(())
    });
    // The power was cut between the journal of `two` and the hold.
    write(&disk, JOURNAL_FILE, include_str!("../contract/examples/task-1.json"));
    world.engine.recover(&world).expect("recovered").expect("a task");
    // `one` touches no service.
    let expected = [("two".to_owned(), true), ("one".to_owned(), true)];
    assert_eq!(*held.lock().expect("no panic"), expected);
    assert!(!world.exists(HOLD_FILE));
}

#[test]
fn arc_4_4_a_call_that_fails_once_or_waits_never_leaves_a_mix() {
    for finish_from in [0, STEPS.len()] {
        for call in 0..calls_of_a_task() {
            let disk = SimulatedDisk::new();
            let failing = world(&disk, finish_from);
            disk.fault_at(call, Fault::Fail);
            let result = failing.engine.run(&failing, &failing.assistant(), Actor::ORNIS);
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
            waiting
                .engine
                .run(&waiting, &waiting.assistant(), Actor::ORNIS)
                .expect("done");
            assert!(waiting.is_done());
        }
    }
}

#[test]
fn prc_7_2_a_journal_that_no_assistant_knows_keeps_the_hold() {
    let journal = include_str!("../contract/examples/task-1.json").replace("invented", "unknown");
    let hold = include_str!("../contract/examples/hold-1.json");
    let unsettled = TaskError::Unsettled {
        assistant: "unknown".into(),
    };
    let version_2 = "{\"version\":2}";
    let cut_short = &hold[..hold.len() / 2];
    for ((journal, hold), expected) in [
        ((journal.as_str(), hold), unsettled),
        ((version_2, hold), TaskError::Unknown(JOURNAL_FILE)),
        ((journal.as_str(), cut_short), TaskError::Unknown(HOLD_FILE)),
    ]
    .into_iter()
    .chain([version_2, cut_short, ""].map(|hold| (("", hold), TaskError::Unknown(HOLD_FILE))))
    {
        let disk = SimulatedDisk::new();
        let world = world(&disk, 0);
        if !journal.is_empty() {
            write(&disk, JOURNAL_FILE, journal);
        }
        write(&disk, HOLD_FILE, hold);
        let before = disk.read(&file(HOLD_FILE));
        assert_eq!(world.engine.recover(&world), Err(expected.clone()));
        assert_eq!(
            world.engine.run(&world, &world.assistant(), Actor::ORNIS),
            Err(expected)
        );
        assert_eq!(disk.read(&file(HOLD_FILE)), before);
        assert_eq!(world.exists(JOURNAL_FILE), !journal.is_empty());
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

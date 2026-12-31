//! The engine of the assistants: the order of what it writes, the checks, the undoing and the
//! lock (PRC-7, PRC-8.3, ADM-7.1, EXP-1.3, EXP-3.3, EXP-3.4, ARC-4.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{Disk, Fault, Room, SimulatedDisk, SimulatedRoom};
use ornis_record::{Action, Actor};
use ornis_task::{Failure, HOLD_FILE, JOURNAL_FILE, LOCK_FILE, RoomNeeded, TaskError};
use serde_json::Value;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use support::{STEPS, World, error, file, now};

fn world(disk: &SimulatedDisk) -> World {
    World::start(Arc::new(disk.clone()), STEPS.len())
}

fn document(disk: &SimulatedDisk, name: &str) -> Option<Value> {
    let bytes = disk.read(&file(name)).expect("readable")?;
    Some(serde_json::from_slice(&bytes).expect("a JSON document"))
}

#[test]
fn prc_7_1_and_prc_7_3_the_journal_and_the_hold_are_written_before_each_step() {
    let disk = SimulatedDisk::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (kept, inside) = (seen.clone(), disk.clone());
    let world = world(&disk).with(move |step, phase, _| {
        if phase == "apply" {
            let journal = document(&inside, JOURNAL_FILE).expect("a journal");
            let hold = document(&inside, HOLD_FILE).map(|hold| hold["services"].clone());
            kept.lock()
                .expect("no panic")
                .push((step.to_owned(), journal["progress"].clone(), hold));
        }
        Ok(())
    });
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    let applying = |step: &str| serde_json::json!({ "phase": "applying", "step": step });
    let held = Some(serde_json::json!(["service-three", "service-two"]));
    let expected = [
        ("one".into(), applying("one"), None),
        ("two".into(), applying("two"), held.clone()),
        ("three".into(), applying("three"), held),
    ];
    assert_eq!(*seen.lock().expect("no panic"), expected);
    assert!(world.is_done());
    assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE));
    assert_eq!(world.disk.read(&file(LOCK_FILE)), Ok(Some(Vec::new())));
    assert_eq!(world.recorded(), [(Action::Backup, "done".into())]);
}

#[test]
fn exp_1_3_case_2_every_unmet_precondition_is_stated_and_nothing_changes() {
    let world = world(&SimulatedDisk::new());
    let world = world.with(|step, phase, _| {
        if phase == "check" && step != "two" {
            Err(error())
        } else {
            Ok(())
        }
    });
    let refused = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    assert_eq!(refused, Err(TaskError::Refused(vec![error(), error()])));
    assert!(!world.is_done() && !world.exists(JOURNAL_FILE) && !world.exists(HOLD_FILE));
    assert!(world.recorded().is_empty());
}

#[test]
fn prc_7_2_a_refused_task_whose_journal_stayed_blocks_no_other() {
    let refusing = |disk| world(disk).with(|_, phase, _| if phase == "check" { Err(error()) } else { Ok(()) });
    let whole = SimulatedDisk::new();
    let one = refusing(&whole);
    assert!(one.engine.run(&one, &one.assistant(), Actor::ORNIS).is_err());
    // The last call of a refused task removes its journal.
    let disk = SimulatedDisk::new();
    let refusing = refusing(&disk);
    disk.fault_at(whole.calls() - 1, Fault::Fail);
    let refused = refusing.engine.run(&refusing, &refusing.assistant(), Actor::ORNIS);
    assert!(refused.is_err() && refusing.exists(JOURNAL_FILE));
    let next = world(&disk);
    next.engine
        .run(&next, &next.assistant(), Actor::ORNIS)
        .expect("the next one runs");
    let settled = (Action::TaskSettled, "undone".to_owned());
    assert_eq!(next.recorded(), [settled, (Action::Backup, "done".to_owned())]);
}

#[test]
fn prc_8_3_a_task_without_room_is_refused_before_its_first_step() {
    let world = world(&SimulatedDisk::new());
    let room = SimulatedRoom::new(Room { free: 99, total: 1_000 });
    let mut assistant = world.assistant();
    let code = Some("ORN_BKP_SPACE");
    assistant.room.push(RoomNeeded {
        disk: Arc::new(room.clone()),
        bytes: 100,
        code,
    });
    let no_room = Failure::NoRoom {
        code,
        needed: 100,
        free: 99,
    };
    assert_eq!(
        world.engine.run(&world, &assistant, Actor::ORNIS),
        Err(TaskError::Refused(vec![no_room]))
    );
    assert!(!world.is_done());
    room.set(Ok(Room {
        free: 100,
        total: 1_000,
    }));
    world.engine.run(&world, &assistant, Actor::ORNIS).expect("done");
}

#[test]
fn exp_3_3_case_3_and_exp_3_4_a_step_that_fails_or_is_not_proved_is_undone() {
    for failing in STEPS {
        for phase in ["apply", "verify"] {
            let world = world(&SimulatedDisk::new());
            let world = world.with(move |step, now, _| {
                if step == failing && now == phase {
                    Err(error())
                } else {
                    Ok(())
                }
            });
            let failed = world.engine.run(&world, &world.assistant(), Actor::ORNIS);
            assert_eq!(failed, Err(TaskError::Undone(error())), "{failing} {phase}");
            assert!(!world.is_done() && !world.exists(JOURNAL_FILE) && !world.exists(HOLD_FILE));
            assert_eq!(world.recorded(), [(Action::Backup, "undone".into())]);
        }
    }
}

#[test]
fn prc_7_3_a_task_that_cannot_be_undone_keeps_its_hold_and_stops_every_other() {
    let disk = SimulatedDisk::new();
    let broken = world(&disk).with(|_, phase, _| {
        if phase == "verify" || phase == "undo" {
            Err(error())
        } else {
            Ok(())
        }
    });
    let unsettled = Err(TaskError::Unsettled {
        assistant: "invented".into(),
    });
    let mut assistant = broken.assistant();
    assistant.steps.remove(0);
    assert_eq!(broken.engine.run(&broken, &assistant, Actor::ORNIS), unsettled);
    assert!(broken.exists(HOLD_FILE) && broken.exists(JOURNAL_FILE));
    let later = world(&disk);
    assert_eq!(later.engine.run(&later, &later.assistant(), Actor::ORNIS), unsettled);
    assert!(later.exists(HOLD_FILE));
}

/// A task that goes on after what its services do: they are held again only while it is undone.
#[test]
fn prc_7_3_a_step_that_gives_the_services_back_ends_the_hold_before_the_task_ends() {
    let disk = SimulatedDisk::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (held, state) = (seen.clone(), disk.clone());
    let fails = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let is_failing = fails.clone();
    let mut world = world(&disk).touching_all().with(move |step, phase, _| {
        if phase == "check" {
            return Ok(());
        }
        let hold = state.read(&file(HOLD_FILE)).expect("readable").is_some();
        held.lock().expect("no panic").push(format!("{phase} {step} {hold}"));
        let is_last = step == "three" && phase == "apply" && is_failing.load(std::sync::atomic::Ordering::SeqCst);
        if is_last { Err(error()) } else { Ok(()) }
    });
    world.gives_back = Some("two");
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    let said = std::mem::take(&mut *seen.lock().expect("no panic"));
    let expected = [
        "apply one true",
        "verify one true",
        "apply two false",
        "verify two false",
        "apply three false",
        "verify three false",
    ];
    assert_eq!(said, expected);
    fails.store(true, std::sync::atomic::Ordering::SeqCst);
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect_err("undone");
    let said = std::mem::take(&mut *seen.lock().expect("no panic"));
    assert_eq!(
        said[4..],
        [
            "apply three false",
            "undo three false",
            "undo two false",
            "undo one true"
        ]
    );
    assert!(!world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE));
}

#[test]
fn adm_7_1_case_8_a_second_task_is_refused_naming_the_first_and_its_end() {
    let disk = SimulatedDisk::new();
    let (reached, wait_reached) = mpsc::channel();
    let (go_on, wait_go_on) = mpsc::channel::<()>();
    let wait_go_on = Mutex::new(wait_go_on);
    let first = world(&disk).with(move |step, phase, _| {
        if step == "two" && phase == "apply" {
            reached.send(()).expect("the test waits");
            wait_go_on.lock().expect("no panic").recv().expect("the test goes on");
        }
        Ok(())
    });
    std::thread::scope(|scope| {
        let running = scope.spawn(|| first.engine.run(&first, &first.assistant(), Actor::ORNIS));
        wait_reached.recv().expect("the first task runs");
        let second = world(&disk);
        let refused = second.engine.run(&second, &second.assistant(), Actor::ORNIS);
        let Err(TaskError::Busy(holder)) = refused else {
            unreachable!("{refused:?}");
        };
        assert_eq!(holder.assistant, "invented");
        assert_eq!(holder.expected_end, now() + Duration::from_secs(600));
        go_on.send(()).expect("the first task waits");
        assert!(running.join().expect("no panic").is_ok());
    });
    assert!(first.is_done());
}

#[test]
fn arc_4_1_one_identifier_is_in_every_line_in_the_step_and_in_the_record() {
    let world = world(&SimulatedDisk::new());
    let handed = Arc::new(Mutex::new(Vec::new()));
    let kept = handed.clone();
    let world = world.with(move |_, _, context| {
        kept.lock().expect("no panic").push(context.task());
        Ok(())
    });
    let task = world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    assert!(handed.lock().expect("no panic").iter().all(|given| *given == task));
    assert!(world.entries().iter().all(|entry| entry.task == task));
    let lines = world.log.lines();
    assert!(lines.iter().all(|line| line.task == Some(task.to_string())));
    let messages: Vec<&str> = lines.iter().map(|line| line.message.as_str()).collect();
    assert_eq!(messages[3], "step one of the task: apply");
    assert_eq!(messages.last(), Some(&"the task ended: done"));
    let other = world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    assert_ne!(other, task);
}

#[test]
fn adm_6_1_an_entry_that_could_not_be_written_is_written_before_the_next_task() {
    let whole = SimulatedDisk::new();
    let one = world(&whole);
    one.engine.run(&one, &one.assistant(), Actor::ORNIS).expect("done");
    // The calls of a whole task end with the entry, its head (two) and the journal removed.
    let entry = whole.calls() - 4;
    let disk = SimulatedDisk::new();
    let world = world(&disk);
    disk.fault_at(entry, Fault::Fail);
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("what it did stands");
    assert!(world.recorded().is_empty() && world.exists(JOURNAL_FILE) && !world.exists(HOLD_FILE));
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    let done = (Action::Backup, "done".to_owned());
    assert_eq!(world.recorded(), [done.clone(), done]);
}

/// The start of one service holds the lock for minutes, and has no journal: that is no fault of the disk.
#[test]
fn adm_7_1_a_lock_without_a_journal_is_held_and_nothing_failed() {
    let disk = SimulatedDisk::new();
    let world = world(&disk);
    let lock = disk.lock(&file(LOCK_FILE)).expect("no failure").expect("free");
    let run = || world.engine.run(&world, &world.assistant(), Actor::ORNIS);
    assert_eq!(run(), Err(TaskError::Held));
    assert_eq!(world.engine.recover(&world), Err(TaskError::Held));
    assert!(!world.exists(JOURNAL_FILE) && !world.exists(HOLD_FILE));
    drop(lock);
    assert!(run().is_ok());
}

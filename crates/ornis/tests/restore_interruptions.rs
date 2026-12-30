//! A restore interrupted and broken at every call of every door (ARC-2.3, ARC-4.4, BKP-5.7): the installation is the restored
//! one or the one of before, whole, and a restore after that works.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod support;

use ornis::backup::KeptBackup;
use ornis::identity::Asker;
use ornis::restore::{NotRestored, Source};
use ornis_access::Assignment;
use ornis_durable::{Disk, Fault, SimulatedDisk};
use ornis_record::Action;
use ornis_task::TaskError;
use support::restoring::locked;
use support::rotating::backups::DAY;
use support::rotating::host::faults::Broken;
use support::{Running, World, subject};

const FIRST: &str = "of the first day";
const SECOND: &str = "of the second day";

/// The second day: a person of the backup was removed since it.
fn on_the_second_day(test: &str) -> (World, KeptBackup) {
    let world = World::new(test);
    world.add("leo", Assignment::Author);
    let running = world.start();
    let monday = running.back_up();
    let eva = Asker::SignedIn(subject("eva"));
    running.people().remove(&eva, &subject("leo")).expect("removed");
    world.write(SECOND);
    world.rotating.computer.clock.advance(DAY);
    (world, monday)
}

/// Bring `ornis` to a rest: whoever only lost an answer goes on as every minute, and after a cut the computer starts again.
fn settle(world: &World, running: Running, is_cut: bool, context: &str) -> Running {
    world.start_again(is_cut);
    if !is_cut {
        for _ in 0..3 {
            let _goes_on = running.go_on();
        }
        if !running.engine.has_a_task() {
            running.backups.doors.start_paused();
            return running;
        }
    }
    drop(running);
    let running = world.start();
    let settled = running.recover();
    assert!(settled.is_ok(), "{context}: {settled:?}\n{}", world.story());
    running
}

/// Whether the installation is the restored one; any mix of both fails the test.
fn is_restored(world: &World, running: &Running, context: &str) -> bool {
    running.is_open(world, context);
    let is_restored = world.written() == FIRST;
    assert!(is_restored || world.written() == SECOND, "{context}");
    let people = running.everybody();
    assert!(people.person(&subject("leo")).expect("known").is_removed, "{context}");
    assert!(
        people.person(&subject("eva")).expect("known").group().is_some(),
        "{context}"
    );
    let archives = world.rotating.computer.files().into_iter();
    let archives = archives.filter(|name| name.contains("archive")).count();
    assert_eq!(archives, usize::from(is_restored), "{context}");
    assert_eq!(running.restores.archive().is_some(), is_restored, "{context}");
    let last = running.entries().pop().expect("an entry");
    let of_a_restore = [Some(Action::Restore), Some(Action::TaskSettled)].contains(&last.action.known());
    assert!(!is_restored || of_a_restore, "{context}: {last:?}");
    let kept = world.state("backups.json").expect("a list");
    let kept: serde_json::Value = serde_json::from_slice(&kept).expect("JSON");
    assert_eq!(kept["paused"], serde_json::json!([]), "{context}");
    is_restored
}

/// Break the restore at the calls `first`, `first + step`, … with `fault`: how many ended restored, and how many as before.
fn at_every_call(fault: Broken, (first, step): (usize, usize)) -> (usize, usize) {
    let (mut whole, mut undone) = (0, 0);
    for call in (first..4000).step_by(step) {
        let (world, monday) = on_the_second_day(&format!("{fault:?}-{first}"));
        let running = world.start();
        world.rotating.faults.at(call, fault);
        let before = world.rotating.faults.calls();
        let ended = running.restore(&monday, world.sheet());
        let is_reached = world.rotating.faults.calls() - before > call;
        let context = format!("{fault:?} at the call {call}: {ended:?}");
        let running = settle(&world, running, fault.is_cut(), &context);
        if is_restored(&world, &running, &context) {
            whole += 1;
        } else {
            undone += 1;
            // Nothing of it is left that a new one would meet.
            world.rotating.computer.clock.advance(DAY);
            let again = running.restore(&monday, world.sheet());
            assert!(again.is_ok(), "{context}: {again:?}\n{}", world.story());
            assert!(is_restored(&world, &running, &context));
        }
        if !is_reached {
            return (whole, undone);
        }
    }
    unreachable!("it never ends")
}

/// How many threads share the calls of one fault: the tests of the other faults run beside.
const PARTS: usize = 2;

fn in_parts(fault: Broken) -> (usize, usize) {
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..PARTS)
            .map(|part| scope.spawn(move || at_every_call(fault, (part, PARTS))))
            .collect();
        let ended = parts.into_iter().map(|part| part.join().expect("every call"));
        ended.fold((0, 0), |sum, part| (sum.0 + part.0, sum.1 + part.1))
    })
}

/// The backup `monday` on a stick, and what takes that out.
fn on_a_stick(world: &World, monday: &KeptBackup) -> (Source, impl FnOnce() + Send + 'static) {
    let (volumes, disk) = (&world.rotating.computer.volumes, SimulatedDisk::new());
    let file = Running::source(monday).file;
    let content = world.rotating.computer.disk.read(&file).expect("read").expect("a file");
    disk.write(&file, &content).expect("written");
    volumes.connect("/mnt/stick", disk, world.rotating.computer.room.clone());
    let source = Source {
        folder: "/mnt/stick".into(),
        ..Running::source(monday)
    };
    let volumes = volumes.clone();
    (source, move || volumes.take_out(std::path::Path::new("/mnt/stick")))
}

/// Case 33: when the disk of the backup is taken out while it is restored, everything is as before.
#[test]
fn bkp_5_7_case_33_a_file_that_is_no_longer_there_brings_back_what_was_before() {
    let (world, monday) = on_the_second_day("taken-out");
    let (source, out) = on_a_stick(&world, &monday);
    let running = world.start();
    let found = running.restores.look(&source, Some(&world.sheet())).expect("found");
    *locked(&world.happens) = Some(("backup", Box::new(out)));
    let ended = running.restore_found(&found, Some(world.sheet()));
    assert!(
        matches!(ended, Err(NotRestored::Task(TaskError::Undone(_)))),
        "{ended:?}"
    );
    assert!(!is_restored(&world, &running, "taken out"));
}

/// Whether the cut before the call `call` came before the end of a restore whose file is gone when the computer starts again.
fn goes_on_without_its_file(call: usize) -> bool {
    let (world, monday) = on_the_second_day(&format!("gone-{}", call % PARTS));
    let (source, out) = on_a_stick(&world, &monday);
    let running = world.start();
    let found = running.restores.look(&source, Some(&world.sheet())).expect("found");
    world.rotating.faults.at(call, Broken::CutBefore);
    let before = world.rotating.faults.calls();
    let _cut = running.restore_found(&found, Some(world.sheet()));
    let is_reached = world.rotating.faults.calls() - before > call;
    drop(running);
    out();
    world.start_again(true);
    let running = world.start();
    let _ended = running.restores.settle();
    // One that needs nothing more of its file waits for what it needs, and holds the services.
    if !running.engine.has_a_task() {
        is_restored(&world, &running, &format!("gone at the call {call}"));
    }
    is_reached
}

#[test]
fn arc_2_3_bkp_5_7_case_33_after_a_cut_and_without_its_file_every_module_runs_again() {
    std::thread::scope(|scope| {
        for part in 0..PARTS {
            scope.spawn(move || {
                let mut calls = (part..4000).step_by(PARTS);
                assert!(calls.any(|call| !goes_on_without_its_file(call)), "it never ends");
            });
        }
    });
}

#[test]
fn arc_4_4_bkp_5_7_case_30_a_call_that_fails_leaves_the_restored_installation_or_the_one_of_before() {
    let (whole, undone) = in_parts(Broken::Before);
    assert!(whole > 3 && undone > 20, "{whole} and {undone}");
}

#[test]
fn arc_4_4_bkp_5_7_case_30_an_answer_that_is_lost_does_the_same() {
    let (whole, undone) = in_parts(Broken::After);
    assert!(whole > 3 && undone > 20, "{whole} and {undone}");
}

#[test]
fn arc_2_3_bkp_5_7_case_33_a_cut_before_every_call_goes_on_without_a_key() {
    let (whole, undone) = in_parts(Broken::CutBefore);
    assert!(whole > 20 && undone > 0, "{whole} and {undone}");
}

#[test]
fn arc_2_3_bkp_5_7_case_33_a_cut_after_every_call_goes_on_without_a_key() {
    let (whole, undone) = in_parts(Broken::CutAfter);
    assert!(whole > 20 && undone > 0, "{whole} and {undone}");
}

/// The restore while the disk that `of` names is full from one of its calls on, until there is room: how many ended restored,
/// and how many as before.
fn on_a_full_disk(test: &str, of: fn(&World) -> &SimulatedDisk) -> (usize, usize) {
    let (mut whole, mut undone) = (0, 0);
    for call in 0..4000 {
        let (world, monday) = on_the_second_day(test);
        let running = world.start();
        let disk = of(&world);
        disk.fault_at(call, Fault::FillAfter(0));
        let before = disk.calls();
        let ended = running.restore(&monday, world.sheet());
        let is_reached = disk.calls() - before > call;
        disk.make_room();
        let context = format!("{test} at the call {call}: {ended:?}");
        let running = settle(&world, running, false, &context);
        if is_restored(&world, &running, &context) {
            whole += 1;
        } else {
            undone += 1;
        }
        if !is_reached {
            assert!(ended.is_ok(), "{context}");
            return (whole, undone);
        }
    }
    unreachable!("it never ends")
}

#[test]
fn arc_4_4_bkp_5_7_a_full_disk_of_the_state_leaves_the_restored_installation_or_the_one_of_before() {
    let (whole, undone) = on_a_full_disk("full-state", |world| &world.rotating.computer.state);
    assert!(whole > 1 && undone > 10, "{whole} and {undone}");
}

#[test]
fn arc_4_4_bkp_5_7_a_full_disk_of_the_configuration_does_the_same() {
    let (whole, undone) = on_a_full_disk("full-configuration", |world| &world.configuration);
    assert!(whole > 0 && undone > 0, "{whole} and {undone}");
}

/// A restore over an installation whose authority cannot be read, and in which a person was invited after the backup, cut before the
/// call `call`: what its outcome names, when it ended restored, and whether the cut came before its end.
fn names_after_a_cut(call: usize) -> (Option<(Vec<String>, usize)>, bool) {
    let world = World::new(&format!("names-{}", call % PARTS));
    let running = world.start();
    let monday = running.back_up();
    let eva = Asker::SignedIn(subject("eva"));
    let invited = running.people().invite(&eva, "Zoe", None, Assignment::Reader);
    invited.expect("invited");
    *locked(&world.folders.unreadable) = vec!["issuing-helper".to_owned()];
    world.rotating.computer.clock.advance(DAY);
    let running = world.start();
    world.rotating.faults.at(call, Broken::CutBefore);
    let before = world.rotating.faults.calls();
    let mut ended = running.restore(&monday, world.sheet());
    let is_reached = world.rotating.faults.calls() - before > call;
    if is_reached {
        drop(running);
        world.start_again(true);
        let running = world.start();
        ended = running.restores.settle();
    }
    let named = ended.ok().map(|ended| (ended.from_backup, ended.not_given.len()));
    (named, is_reached)
}

/// The names are the same after a cut at any call; whoever was cut before the first step or after the end is told nothing.
#[test]
fn arc_2_3_bkp_5_7_case_33_after_a_cut_the_outcome_names_the_same() {
    let whole = Some((vec!["issuing-helper".to_owned()], 1));
    let of_part = |part: usize| {
        let mut told = 0;
        for call in (part..4000).step_by(PARTS) {
            let (named, is_reached) = names_after_a_cut(call);
            assert!(
                named.is_none() || named == whole,
                "cut before the call {call}: {named:?}"
            );
            told += usize::from(named.is_some());
            if !is_reached {
                assert_eq!(named, whole);
                return told;
            }
        }
        unreachable!("it never ends")
    };
    let told: usize = std::thread::scope(|scope| {
        let parts: Vec<_> = (0..PARTS).map(|part| scope.spawn(move || of_part(part))).collect();
        parts.into_iter().map(|part| part.join().expect("every call")).sum()
    });
    assert!(told > 50, "{told}");
}

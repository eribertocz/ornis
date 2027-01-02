//! The undo of a restore after everything changed (BKP-5.5, case 29).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod support;

use ornis::backup::Kind;
use ornis::identity::Asker;
use ornis::restore::NotRead;
use ornis::rotation::Order;
use ornis_access::{Assignment, ConfirmedAction};
use ornis_durable::SimulatedDisk;
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, Outcome, Target, TargetMember};
use std::path::Path;
use support::rotating::backups::{CHOSEN, DAY};
use support::{World, next_day, restored, rotations, subject};

#[test]
fn bkp_5_5_case_29_the_undo_keeps_who_was_removed_and_asks_for_the_sheet_once_the_keys_changed() {
    let world = World::new("undone-later");
    world.add("leo", Assignment::Author);
    let monday = world.start().back_up();
    world.write("of the second day");
    world.rotating.computer.clock.advance(DAY);
    let of_monday = world.sheet();
    let running = world.start();
    running.restore(&monday, of_monday.clone()).expect("restored");
    // Between the restore and its undo a person is removed.
    let people = running.people();
    people
        .remove(&Asker::SignedIn(subject("eva")), &subject("leo"))
        .expect("removed");
    let archive = running.restores.archive().expect("an archive");
    let rotated = running.rotations.rotate(
        (&running.engine, &running.rotations),
        rotations::authorized(ConfirmedAction::RotateKeys),
        Order {
            recovery: Some(world.rotating.typed()),
            with_root: false,
            permission: None,
        },
    );
    let code = rotated.expect("rotated").check_code.expect("a check code");
    assert!(
        running.restores.look(&archive, None).is_ok(),
        "the earlier keys are still there"
    );
    running.rotations.keep_check_code(&code).expect("kept");
    world.rotating.computer.clock.advance(DAY);
    running.back_up();
    // The earlier installation key is gone: only the sheet of that time opens the archive.
    let running = world.start();
    let archive = running.restores.archive().expect("still there");
    assert_eq!(running.restores.look(&archive, None), Err(NotRead::WrongKey));
    let found = running.restores.look(&archive, Some(&of_monday)).expect("found");
    running.restore_found(&found, Some(of_monday)).expect("undone");
    assert_eq!(world.written(), "of the second day");
    assert!(running.everybody().person(&subject("leo")).expect("known").is_removed);
    running.is_open(&world, "undone");
    // Without its archive a restore is not undone.
    while let Some(archive) = running.restores.archive() {
        let authorized = rotations::authorized(ConfirmedAction::DeleteArchive);
        running.restores.delete_archive(authorized, &archive).expect("deleted");
    }
    assert_eq!(running.restores.archive(), None);
}

#[test]
fn bkp_5_5_case_29c_the_archive_of_an_earlier_restore_is_never_the_undo_of_a_later_one() {
    const OTHER: &str = "/mnt/other";
    let world = World::new("other-folder");
    let computer = &world.rotating.computer;
    computer
        .volumes
        .connect(OTHER, SimulatedDisk::new(), computer.room.clone());
    let running = world.start();
    let monday = running.back_up();
    next_day(&world, "of the second day");
    restored(&world, &running, &monday, world.sheet());
    assert!(running.restores.archive().is_some());
    running.backups.doors.adopt(Path::new(OTHER)).expect("the folder B");
    assert_eq!(running.restores.archive(), None, "its archive is in the folder A");
    next_day(&world, "of the third day");
    let wednesday = running.back_up();
    next_day(&world, "of the fourth day");
    restored(&world, &running, &wednesday, world.sheet());
    assert!(running.restores.archive().is_some(), "that of the second restore");
    running.backups.doors.adopt(Path::new(CHOSEN)).expect("the folder A");
    let known = running.backups.doors.kept.now();
    assert!(known.archives().any(|known| known.kind == Kind::Archive), "it is there");
    assert_eq!(running.restores.archive(), None, "and undoes nothing of now");
    assert!(running.restores.offered().is_none());
}

#[test]
fn bkp_5_12_what_a_restore_that_was_undone_says_of_the_people_does_not_count() {
    let world = World::new("undone-entries");
    world.add("leo", Assignment::Author);
    world.add("mia", Assignment::Author);
    let running = world.start();
    let monday = running.back_up();
    let (undone, done) = (
        TaskIdentifier::draw(&SystemRandomness).expect("random"),
        TaskIdentifier::draw(&SystemRandomness).expect("random"),
    );
    let of = |name: &str| {
        Target::new()
            .with(TargetMember::Issuer, support::ISSUER)
            .with(TargetMember::Subject, name)
    };
    // The session of a restore took Leo off the list, and then that restore failed; Mia was deactivated by an administrator.
    for (action, target, task) in [
        (Action::PersonDeactivated, of("leo"), undone),
        (Action::Restore, Target::new().with_outcome(Outcome::Undone), undone),
        (Action::PersonDeactivated, of("mia"), done),
    ] {
        let entry = NewEntry {
            actor: Actor::ORNIS,
            action,
            target,
            task,
        };
        let mut record = running.engine.record.lock().expect("no panic");
        record.append(&world.rotating.computer.clock, entry).expect("written");
    }
    next_day(&world, "of the second day");
    restored(&world, &running, &monday, world.sheet());
    let people = running.everybody();
    let is_off = |name: &str| people.person(&subject(name)).expect("known").is_deactivated;
    assert_eq!((is_off("leo"), is_off("mia")), (false, true));
}

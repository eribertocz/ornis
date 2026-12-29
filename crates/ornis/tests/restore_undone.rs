//! The undo of a restore after everything changed (BKP-5.5, case 29).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod support;

use ornis::identity::Asker;
use ornis::restore::NotRead;
use ornis::rotation::Order;
use ornis_access::{Assignment, ConfirmedAction};
use support::rotating::backups::DAY;
use support::{World, rotations, subject};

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

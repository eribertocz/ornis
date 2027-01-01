//! A restore over an installation of which something cannot be read (BKP-5.13, case 35).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod support;

use ornis::backup::Kind;
use ornis::restore::{Allowed, Found, NotRestored, Source};
use ornis_access::ConfirmedAction;
use ornis_catalog::ErrorKey;
use ornis_durable::FileName;
use ornis_task::{Failure, TaskError};
use support::rotating::backups::DAY;
use support::{Running, World, next_day, restored, rotations};

const EXPORT: &str = "ornis-provider-export";

fn confirmed() -> Allowed {
    Allowed::Confirmed(rotations::authorized(ConfirmedAction::Restore))
}

/// The part that stopped a restore, which left everything as before.
fn named(ended: Result<ornis::restore::Restored, NotRestored>) -> String {
    let Err(NotRestored::Task(TaskError::Undone(Failure::Error(error)))) = ended else {
        unreachable!("{ended:?}")
    };
    assert_eq!(error.key(), ErrorKey::RESTORE_UNREADABLE);
    error.value("item").expect("a part").to_owned()
}

/// A backup of the first day, an archive of a restore before, and a provider whose database is damaged since then.
fn damaged(test: &str) -> (World, Running, Found) {
    let world = World::new(test);
    let monday = world.start().back_up();
    next_day(&world, "of the second day");
    let running = world.start();
    restored(&world, &running, &monday, world.sheet());
    next_day(&world, "of the third day");
    world.rotating.computer.computer().failing.insert(EXPORT.into());
    let running = world.start();
    let found = running.restores.look(&Running::source(&monday), Some(&world.sheet()));
    (world, running, found.expect("found"))
}

#[test]
fn bkp_5_13_case_29b_and_case_35_what_cannot_be_read_is_named_and_left_out_only_when_a_person_says_it() {
    let (world, running, found) = damaged("partial");
    // Nobody may leave a part out before a restore stopped because of it.
    let too_soon = running.restore_without(confirmed(), (&found, Some(world.sheet())), &["provider"]);
    assert_eq!(
        too_soon.expect_err("refused").code(),
        Some("ORN_ACS_CONFIRMATION_REQUIRED")
    );
    let files = world.rotating.computer.files();
    assert_eq!(named(running.restore_found(&found, Some(world.sheet()))), "provider");
    assert_eq!(
        (world.written(), world.rotating.computer.files()),
        ("of the third day".into(), files)
    );
    running.is_open(&world, "refused");
    assert!(running.restores.archive().is_some(), "that of the restore before");
    // It is confirmed again, and only that part is left out.
    let other = running.restore_without(confirmed(), (&found, Some(world.sheet())), &["ceyx"]);
    assert!(matches!(other, Err(NotRestored::Unconfirmed(_))), "{other:?}");
    let ended = running.restore_without(confirmed(), (&found, Some(world.sheet())), &["provider"]);
    let ended = ended.expect("restored");
    assert_eq!(world.written(), "of the first day");
    running.is_open(&world, "restored");
    let kept = running.backups.doors.kept.now();
    let last = kept.archives().next_back().expect("an archive").clone();
    assert_eq!(last.kind, Kind::Partial);
    let file = last.file().expect("a name");
    assert_eq!(ended.partial_archive.as_deref(), Some(file.as_str()));
    assert!(world.rotating.computer.files().contains(&file.as_str().to_owned()));
    // Neither it nor the older one undoes this restore (case 29b), and the older one may be restored as any backup.
    assert_eq!(running.restores.archive(), None);
    let earlier = kept
        .archives()
        .find(|known| known.kind == Kind::Archive)
        .expect("there");
    let source = Source {
        kind: Kind::Archive,
        ..Running::source(earlier)
    };
    assert!(running.restores.look(&source, None).is_ok());
    // The next one, once everything can be read again, has its own whole archive.
    world.rotating.computer.computer().failing.clear();
    world.rotating.computer.clock.advance(DAY);
    let ended = running.restore_found(&found, Some(world.sheet())).expect("restored");
    assert_eq!(ended.partial_archive, None);
    assert!(running.restores.archive().is_some());
}

#[test]
fn bkp_5_13_case_35_a_later_step_that_fails_brings_back_the_state_of_before() {
    let (world, running, found) = damaged("partial-fails");
    assert_eq!(named(running.restore_found(&found, Some(world.sheet()))), "provider");
    let files = world.rotating.computer.files();
    world
        .rotating
        .computer
        .computer()
        .failing
        .insert("ornis-nucifraga-restore".into());
    let ended = running.restore_without(confirmed(), (&found, Some(world.sheet())), &["provider"]);
    assert!(
        matches!(ended, Err(NotRestored::Task(TaskError::Undone(_)))),
        "{ended:?}"
    );
    assert_eq!(
        (world.written(), world.rotating.computer.files()),
        ("of the third day".into(), files)
    );
    running.is_open(&world, "as before");
}

#[test]
fn bkp_5_13_the_archive_names_the_module_whose_state_is_damaged() {
    let (world, running, found) = damaged("module");
    let computer = &world.rotating.computer;
    computer.computer().failing.clear();
    for (command, part) in [
        ("ornis-nucifraga-backup", "nucifraga"),
        ("ornis-ceyx-verify-backup", "ceyx"),
    ] {
        computer.computer().failing.insert(command.into());
        assert_eq!(named(running.restore_found(&found, Some(world.sheet()))), part);
        computer.computer().failing.clear();
    }
}

#[test]
fn bkp_5_13_case_36_a_partial_archive_is_never_the_file_of_a_restore() {
    let (world, running, found) = damaged("partial-chosen");
    assert_eq!(named(running.restore_found(&found, Some(world.sheet()))), "provider");
    let ended = running.restore_without(confirmed(), (&found, Some(world.sheet())), &["provider"]);
    let file = ended.expect("restored").partial_archive.expect("an archive");
    let source = Source {
        file: FileName::new(&file).expect("a name"),
        kind: Kind::Partial,
        ..found.source
    };
    let files = world.rotating.computer.files();
    let refused = running.restores.look(&source, None).expect_err("refused");
    assert_eq!(
        refused.message().expect("a text").code(),
        Some("ORN_BKP_INCOMPLETE"),
        "{refused:?}"
    );
    assert_eq!(world.rotating.computer.files(), files);
    running.is_open(&world, "refused");
}

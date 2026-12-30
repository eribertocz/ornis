//! A restore after keys and passkeys changed, and where its own secrets are (BKP-5.1, BKP-5.6, PRI-6).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod support;

use ornis::identity::Asker;
use ornis_access::{Assignment, ConfirmedAction};
use std::sync::Arc;
use support::rotating::backups::DAY;
use support::{World, next_day, restored, rotations, subject};

#[test]
fn bkp_5_6_case_19_a_passkey_that_was_removed_after_the_backup_is_refused() {
    let world = World::new("passkey");
    world.add("leo", Assignment::Author);
    let provider = &world.rotating.provider;
    let leo = subject("leo");
    let lost = world.start().everybody().person(&leo).expect("known").passkeys[0]
        .identifier
        .clone();
    let monday = world.start().back_up();
    let running = world.start();
    let eva = Asker::SignedIn(subject("eva"));
    running.people().remove_passkey(&eva, &leo, &lost).expect("removed");
    let running = world.start();
    restored(&world, &running, &monday, world.sheet());
    assert!(running.everybody().person(&leo).expect("known").passkeys.is_empty());
    assert!(!provider.sign_in(&leo, &lost));
    let eva = running.everybody().person(&subject("eva")).expect("known").passkeys[0]
        .identifier
        .clone();
    assert!(provider.sign_in(&subject("eva"), &eva), "every other one works");
}

/// Case 14: a backup made before the signing key changed, and one made after, each with the sheet of its time.
#[test]
fn bkp_2_6_and_bkp_5_1_case_14_and_case_34_each_backup_restores_with_the_sheet_of_its_time() {
    let world = World::new("each-sheet");
    let running = world.start();
    let monday = running.back_up();
    let of_monday = world.sheet();
    let order = rotations::order(&world.rotating, false);
    let authorized = rotations::authorized(ConfirmedAction::RotateKeys);
    let rotated = running
        .rotations
        .rotate((&running.engine, &running.rotations), authorized, order)
        .expect("rotated");
    let code = rotated.check_code.expect("a check code");
    running.rotations.keep_check_code(&code).expect("kept");
    next_day(&world, "of the second day");
    let tuesday = running.back_up();
    let of_tuesday = world.sheet();
    assert_ne!(of_monday.check_code, of_tuesday.check_code);
    next_day(&world, "of the third day");
    let running = world.start();
    for (backup, other) in [(&monday, &of_tuesday), (&tuesday, &of_monday)] {
        let refused = running
            .restore(backup, other.clone())
            .expect_err("the sheet of another time");
        assert_eq!(refused.code(), Some("ORN_BKP_SIGNATURE_INVALID"));
    }
    restored(&world, &running, &tuesday, of_tuesday);
    assert_eq!(world.written(), "of the second day");
    world.rotating.computer.clock.advance(DAY);
    restored(&world, &running, &monday, of_monday);
    assert_eq!(world.written(), "of the first day");
}

/// PRI-6: nothing that a restore says, writes or logs outside of the secret places has a key, a code or a link.
#[test]
fn bkp_5_7_no_secret_of_a_restore_is_in_its_log_its_record_or_its_state() {
    let world = World::new("no-secret");
    let running = world.start();
    let monday = running.back_up();
    next_day(&world, "of the second day");
    let sheet = world.sheet();
    let running = world.start();
    let (kept, file_key) = (world.folders.clone(), Arc::new(std::sync::Mutex::new(None)));
    let noted = file_key.clone();
    let note = move || *noted.lock().expect("no panic") = kept.kept_key();
    *support::restoring::locked(&world.happens) = Some(("place-restored", Box::new(note)));
    let ended = restored(&world, &running, &monday, sheet.clone());
    let mut texts = vec![format!("{ended:?}"), format!("{:?}", world.rotating.log.lines())];
    for disk in [&world.rotating.computer.state, &world.configuration] {
        use ornis_durable::Disk;
        for (name, _) in disk.files().expect("read") {
            let content = disk.read(&name).expect("read").expect("a file");
            texts.push(String::from_utf8_lossy(&content).into_owned());
        }
    }
    let file_key = file_key.lock().expect("no panic").clone().expect("the key of the file");
    let held = world.rotating.held();
    let secrets = [sheet.recovery.to_string(), file_key, held.secrets["ornis"].clone()];
    for secret in &secrets {
        assert!(!secret.is_empty() && texts.iter().all(|text| !text.contains(secret.as_str())));
    }
}

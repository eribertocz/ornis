//! A new recovery key (BKP-2.5, BKP-2.11), and what is left after a fault at every call.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/rotations.rs"]
mod support;

use ornis::backup::{AllowedBy, Ask};
use ornis::rotation::{Allowed, NotAllowed, NotRotated};
use ornis_access::ConfirmedAction;
use ornis_backup::RecoveryKey;
use ornis_catalog::ErrorKey;
use ornis_record::{Action, Actor, TargetMember};
use support::rotating::backups::DAY;
use support::rotating::host::faults::Broken;
use support::rotating::{Running, World};
use support::{authorized, is_open, settle};

/// Who allows it in a test.
fn allowed(world: &World, by: AllowedBy) -> Allowed {
    match by {
        AllowedBy::Key => Allowed::ByKey(world.typed()),
        AllowedBy::Administrator => {
            world.helper_keys().is_allowed = true;
            Allowed::ByAdministrator
        }
    }
}

/// Whether the new recovery key is in force everywhere. One that is only in one place fails the test.
fn is_changed(world: &World, by: AllowedBy, context: &str) -> bool {
    let (held, in_use) = (world.held(), world.helper_keys().recipient.clone());
    let is_changed = in_use != world.computer.helper.recovery.recipient().to_string();
    assert!(!world.helper_keys().has_waiting_recovery(), "{context}: one waits");
    assert_eq!(held.authority.sealed_to.as_ref(), Some(&in_use), "{context}");
    assert!(!held.keeps_earlier(), "{context}: {held:?}");
    let authority = (held.authority.root, held.authority.intermediate);
    assert_eq!(held.trusted, held.authority.root, "{context}");
    assert!(
        held.leaves.values().all(|leaf| *leaf == authority),
        "{context}: {held:?}"
    );
    // Every device trusts a new root only when the key in use was lost.
    assert_eq!(
        held.authority.root > 0,
        is_changed && by == AllowedBy::Administrator,
        "{context}"
    );
    assert_eq!(
        (world.host.signing_key(), world.sessions()),
        (0, 1),
        "{context}: no other key changes"
    );
    is_open(world, context);
    is_changed
}

fn first_backup(running: &Running) {
    running.backups.make(&running.engine, Actor::ORNIS).expect("a backup");
}

#[test]
fn bkp_2_5_case_15_a_new_recovery_key_and_the_next_good_backup_deletes_the_earlier_ones() {
    for by in [AllowedBy::Key, AllowedBy::Administrator] {
        let world = World::new(&format!("recovery-{by:?}"));
        let running = world.start();
        first_backup(&running);
        world.computer.clock.advance(DAY);
        first_backup(&running);
        let new = running.new_key(allowed(&world, by)).expect("a key");
        assert_eq!(new.groups.groups().count(), 20);
        running.confirm(&new).expect("rotated");
        assert!(is_changed(&world, by, "after"));
        // The earlier ones stay until a good one is made for the new key.
        let of = |running: &Running| {
            let kept = running.backups.doors.kept.now().backups;
            kept.into_iter().map(|backup| backup.recovery).collect::<Vec<_>>()
        };
        let earlier = of(&running);
        assert!(earlier.len() == 2 && earlier[0].is_some() && earlier[0] == earlier[1]);
        world.computer.clock.advance(DAY);
        first_backup(&running);
        let now = of(&running);
        assert!(now.len() == 1 && now[0].is_some() && now[0] != earlier[0]);
        assert_eq!(running.backups.test(None), Ok(()));
        let record = running.engine.record.lock().expect("no panic");
        let entries = record.read(1, 100).expect("read");
        let entry = entries
            .iter()
            .find(|entry| entry.action.known() == Some(Action::KeyRotated));
        let target = &entry.expect("SEC-5.2: an entry").target.known;
        assert_eq!(target.get(TargetMember::Item), Some("recovery-key"));
        let how = match by {
            AllowedBy::Key => "allowed-by-key",
            AllowedBy::Administrator => "allowed-by-administrator",
        };
        assert_eq!(target.get(TargetMember::New), Some(how));
    }
}

/// The disk of an earlier folder may not be there: nobody deletes its backups, and the person reads which folder it is.
#[test]
fn bkp_2_5_and_bkp_1_8_the_backups_of_an_earlier_folder_stay_and_the_folder_is_named() {
    let world = World::new("folders");
    let running = world.start();
    first_backup(&running);
    let earlier = running.backups.doors.kept.now().folder.expect("a folder").path;
    let another = |kept: &mut ornis::backup::KeptBackups| {
        let folder = kept.folder.as_mut().expect("a folder");
        folder.path = "/another/folder".into();
    };
    running.backups.doors.kept.change(another).expect("kept");
    let new = running.new_key(allowed(&world, AllowedBy::Key)).expect("a key");
    let rotated = running.confirm(&new).expect("rotated");
    assert_eq!(rotated.earlier_folders, [earlier]);
}

#[test]
fn bkp_2_11_case_15c_only_the_key_in_use_or_an_administrator_allows_a_new_one() {
    let world = World::new("allowed");
    let running = world.start();
    for typed in [RecoveryKey::generate().expose(), "nothing".to_owned().into()] {
        let refused = running.new_key(Allowed::ByKey(typed));
        let Err(NotAllowed::WrongKey(message)) = refused else {
            unreachable!("another key")
        };
        assert_eq!(
            (message.key(), message.code()),
            (ErrorKey::RECOVERY_KEY_OTHER, Some("ORN_BKP_KEY_WRONG"))
        );
    }
    assert!(!running.rotations.is_new_key_allowed());
    assert_eq!(
        running.new_key(Allowed::ByAdministrator).err(),
        Some(NotAllowed::NotNow)
    );
    // The confirmation of another action is none.
    let wrong = running.rotations.new_recovery_key(
        authorized(ConfirmedAction::ChangeBackupFolder),
        Allowed::ByKey(world.typed()),
    );
    assert_eq!(wrong.err(), Some(NotAllowed::Unconfirmed));
    assert!(!is_changed(&world, AllowedBy::Key, "refused"));
    world.helper_keys().is_allowed = true;
    assert!(running.rotations.is_new_key_allowed());
}

#[test]
fn bkp_2_11_case_15d_of_two_keys_that_were_made_only_the_last_one_is_confirmed_and_only_once() {
    let world = World::new("two");
    let running = world.start();
    let first = running
        .new_key(allowed(&world, AllowedBy::Administrator))
        .expect("a key");
    let second = running.new_key(Allowed::ByAdministrator).expect("a key");
    // The first one does not wait any more.
    assert!(running.confirm(&first).is_err());
    world.faults.start_again();
    let second = if world.helper_keys().has_waiting_recovery() {
        second
    } else {
        running.new_key(Allowed::ByAdministrator).expect("a key")
    };
    running.confirm(&second).expect("rotated");
    assert!(is_changed(&world, AllowedBy::Administrator, "confirmed"));
    assert!(running.confirm(&second).is_err(), "the permission is spent");
    assert_eq!(
        running.new_key(Allowed::ByAdministrator).err(),
        Some(NotAllowed::NotNow)
    );
    assert!(is_changed(&world, AllowedBy::Administrator, "once"));
}

#[test]
fn bkp_2_2_another_group_changes_nothing_and_a_cancelled_key_is_forgotten() {
    let world = World::new("group");
    let running = world.start();
    let new = running.new_key(allowed(&world, AllowedBy::Key)).expect("a key");
    let refused = running
        .rotations
        .confirm_recovery_key((&running.engine, &running.rotations), &new, "????");
    let Err(NotRotated::WrongGroup(message)) = refused else {
        unreachable!("another group")
    };
    assert_eq!(message.key(), ErrorKey::RECOVERY_KEY_GROUP);
    assert!(world.helper_keys().has_waiting_recovery(), "it may be typed again");
    running.rotations.forget_new_recovery_key();
    assert!(!is_changed(&world, AllowedBy::Key, "cancelled"));
    assert!(running.confirm(&new).is_err());
    assert!(!is_changed(&world, AllowedBy::Key, "it was cancelled"));
}

#[test]
fn bkp_2_11_case_15e_a_fault_or_a_cut_at_every_call_leaves_the_key_in_use_or_the_new_one_everywhere() {
    for by in [AllowedBy::Key, AllowedBy::Administrator] {
        for fault in Broken::ALL {
            let (mut changed, mut undone) = (0, 0);
            for call in 0..300 {
                let world = World::new(&format!("recovery-cut-{by:?}-{fault:?}"));
                let running = world.start();
                let new = running.new_key(allowed(&world, by)).expect("a key");
                let calls = world.faults.calls();
                world.faults.at(call, fault);
                let rotated = running.confirm(&new);
                let is_over = world.faults.calls() - calls <= call;
                let context = format!("{by:?}, {fault:?} at the call {call}: {rotated:?}");
                let running = settle(&world, running, fault.is_cut(), &context);
                if world.helper_keys().has_waiting_recovery() {
                    // Nobody cut it: the person cancels, or types the group again.
                    assert!(!fault.is_cut() && rotated.is_err(), "{context}");
                    running.rotations.forget_new_recovery_key();
                }
                if is_changed(&world, by, &context) {
                    changed += 1;
                } else {
                    assert!(rotated.is_err(), "{context}");
                    undone += 1;
                }
                if is_over {
                    break;
                }
            }
            assert!(changed > 2 && undone > 2, "{by:?}, {fault:?}: {changed} and {undone}");
        }
    }
}

#[test]
fn bkp_2_11_no_new_key_is_in_a_log_a_file_or_an_error() {
    let world = World::new("unshown");
    let running = world.start();
    let new = running.new_key(allowed(&world, AllowedBy::Key)).expect("a key");
    let rotated = running.confirm(&new).expect("rotated");
    let ask = Ask::MakeRecoveryKey {
        recovery: Some(world.typed()),
    };
    let mut said = format!("{new:?}{rotated:?}{ask:?}{:?}", world.log.lines());
    for name in ["record.jsonl", "backups.json", "notices.json"] {
        let content = support::rotating::backups::read(&world.computer.state, name).unwrap_or_default();
        said.push_str(&String::from_utf8_lossy(&content));
    }
    // The last group is one letter, which is in every text.
    for group in new.groups.groups().filter(|group| group.len() > 1) {
        assert!(!said.contains(group), "{group}");
    }
    assert!(!said.contains(world.typed().as_str()));
}

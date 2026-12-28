//! "Rotate keys" (SEC-5): every key of an installation at once, and what is left after a fault at every call.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/rotations.rs"]
mod support;

use ornis::backup::Ask;
use ornis::network::Change;
use ornis::rotation::{NotRotated, Order, StillToChange};
use ornis_access::ConfirmedAction;
use ornis_catalog::ErrorKey;
use ornis_notices::Cause;
use ornis_record::{Action, Actor, TargetMember};
use ornis_task::{Failure, TaskError};
use std::collections::BTreeSet;
use support::rotating::host::faults::Broken;
use support::rotating::{World, permission};
use support::{authorized, is_new, is_open, order, settle};

#[test]
fn sec_5_1_case_4_every_key_is_new_and_then_a_person_signs_in_and_a_backup_works() {
    for with_root in [false, true] {
        let world = World::new(&format!("every-{with_root}"));
        let running = world.start();
        let before = world.held();
        let earlier = running
            .backups
            .make(&running.engine, Actor::ORNIS)
            .expect("a backup of before");
        assert!(world.sessions() > 0);
        let rotated = running.rotate(order(&world, with_root)).expect("rotated");
        assert!(is_new(&world, "after"));
        let held = world.held();
        assert_eq!(held.authority.root != before.authority.root, with_root);
        assert_ne!(held.authority.intermediate, before.authority.intermediate);
        assert_eq!(
            held.authority.sealed_to, before.authority.sealed_to,
            "the recovery key is the same"
        );
        assert_eq!(rotated.still, []);
        assert!(rotated.check_code.is_some());
        // A person signs in, and a backup is made and tested; the earlier one passes with the keys of its time.
        assert!(world.sign_in());
        world.computer.clock.advance(support::rotating::backups::DAY);
        let made = running.backups.make(&running.engine, Actor::ORNIS).expect("a backup");
        assert_eq!(running.backups.test(None), Ok(()));
        assert_eq!(
            made.check_code, earlier.check_code,
            "its sheet is not kept yet (BKP-2.6)"
        );
        let record = running.engine.record.lock().expect("no panic");
        let entries = record.read(1, 100).expect("read");
        let entry = entries
            .iter()
            .find(|entry| entry.action.known() == Some(Action::KeyRotated));
        let entry = entry.expect("SEC-5.2: an entry");
        assert!(matches!(&entry.actor, Actor::Person { subject, .. } if subject == "ana"));
        let item = if with_root { "keys-and-root" } else { "keys" };
        assert_eq!(entry.target.known.get(TargetMember::Item), Some(item));
    }
}

#[test]
fn sec_5_3_case_5_a_fault_or_a_cut_at_every_call_leaves_every_key_new_or_every_key_as_before() {
    for fault in Broken::ALL {
        let (mut new, mut undone) = (0, 0);
        for call in 0..600 {
            let world = World::new(&format!("cut-{fault:?}"));
            let running = world.start();
            let order = order(&world, call % 2 == 0);
            let calls = world.faults.calls();
            world.faults.at(call, fault);
            let rotated = running.rotate(order);
            let is_over = world.faults.calls() - calls <= call;
            let context = format!("{fault:?} at the call {call}: {rotated:?}");
            let running = settle(&world, running, fault.is_cut(), &context);
            if is_new(&world, &context) {
                new += 1;
            } else {
                assert!(rotated.is_err(), "{context}");
                undone += 1;
            }
            // Whatever it was, the next one works.
            if call % 10 == 0 {
                running.rotate(support::order(&world, false)).expect("the next one");
                assert!(is_new(&world, &context));
            }
            if is_over {
                break;
            }
        }
        assert!(new > 10 && undone > 20, "{fault:?}: {new} and {undone}");
    }
}

#[test]
fn sec_5_3_the_provider_that_fails_at_any_call_leaves_every_key_new_or_every_key_as_before() {
    use ornis_identity::ProviderFault;
    for fault in [ProviderFault::Before, ProviderFault::After] {
        let mut new = 0;
        for call in 1..60 {
            let world = World::new(&format!("provider-{fault:?}"));
            let running = world.start();
            world.provider.fail_at(call, fault);
            let rotated = running.rotate(order(&world, false));
            let is_over = world.provider.calls() < call;
            world.provider.repair();
            let context = format!("{fault:?} at the call {call}: {rotated:?}");
            let _running = settle(&world, running, false, &context);
            new += usize::from(is_new(&world, &context));
            if is_over {
                break;
            }
        }
        assert!(new > 1);
    }
}

/// The keys that the provider publishes decide, and not how its command ended.
#[test]
fn sec_5_4_case_5b_the_keys_that_the_provider_publishes_say_whether_the_rotation_is_undone_or_finished() {
    let world = World::new("command");
    let running = world.start();
    world.host.break_the_command(Some(false));
    let rotated = running.rotate(order(&world, false));
    assert!(rotated.as_ref().is_err_and(support::is_undone), "{rotated:?}");
    assert!(!is_new(&world, "the same key"));
    assert!(!running.engine.has_a_task());
    world.host.break_the_command(Some(true));
    running.rotate(order(&world, false)).expect("its key is another one");
    assert!(is_new(&world, "another key"));
    // It does not start after its command: it is tried every minute, and ends once it does.
    let world = World::new("does-not-start");
    let running = world.start();
    world.host.break_the_command(Some(true));
    world.host.is_dead_after_the_command(true);
    let rotated = running.rotate(order(&world, false));
    assert!(
        matches!(rotated, Err(NotRotated::Task(TaskError::Unfinished { .. }))),
        "{rotated:?}"
    );
    let gone_on = running.engine.go_on_waiting(&running.rotations);
    assert!(matches!(gone_on, Err(TaskError::Unfinished { .. })), "{gone_on:?}");
    assert!(!world.computer.stopped().is_empty(), "the modules stay stopped");
    world.host.is_dead_after_the_command(false);
    let settled = running
        .engine
        .go_on_waiting(&running.rotations)
        .expect("it starts")
        .expect("one");
    running.rotations.backups.start_paused();
    assert!(settled.finished && is_new(&world, "it started"));
    // Nobody knows its keys now: nothing begins.
    let world = World::new("silent");
    let running = world.start();
    world.host.becomes(ornis::identity::ProviderPhase::Off);
    assert_eq!(running.rotate(order(&world, false)), Err(NotRotated::NotReady));
    assert!(world.computer.done().iter().all(|done| !done.starts_with("stop")));
}

#[test]
fn sec_5_4_case_5c_and_net_2_9_with_a_local_authority_nothing_begins_without_the_recovery_key_in_use() {
    let world = World::new("key");
    let running = world.start();
    let other = ornis_backup::RecoveryKey::generate().expose();
    for recovery in [None, Some(other), Some("typed by a person".to_owned().into())] {
        let order = Order {
            recovery,
            ..Order::default()
        };
        let Err(NotRotated::Refused(failures)) = running.rotate(order) else {
            unreachable!("another key")
        };
        assert_eq!(
            failures.iter().map(Failure::key).collect::<Vec<_>>(),
            [Some(ErrorKey::RECOVERY_KEY_OTHER)]
        );
        assert!(!is_new(&world, "refused"));
    }
    assert!(
        world.computer.done().iter().all(|done| !done.starts_with("stop")),
        "nothing stopped"
    );
    // As it is written on the sheet, in groups and in any case.
    let typed = world.typed().to_lowercase();
    let typed: Vec<&str> = (0..typed.len())
        .step_by(4)
        .map(|start| &typed[start..typed.len().min(start + 4)])
        .collect();
    let order = Order {
        recovery: Some(typed.join(" ").into()),
        ..Order::default()
    };
    running.rotate(order).expect("rotated");
    // The confirmation of another action is none (ACS-3.5).
    let wrong = authorized(ConfirmedAction::ChangeBackupFolder);
    let refused = running
        .rotations
        .rotate((&running.engine, &running.rotations), wrong, Order::default());
    assert_eq!(refused, Err(NotRotated::Unconfirmed));
}

#[test]
fn sec_5_1_the_permission_of_the_domain_changes_when_a_person_gives_a_new_one() {
    let mut world = World::new("domain");
    (world.with_authority, world.is_public) = (false, true);
    let running = world.start();
    let key_name = |world: &World| world.held().permission.1;
    let given = |name: &str| Order {
        permission: Some(permission(name)),
        ..Order::default()
    };
    // One that the DNS server refuses changes nothing else.
    let refused = running.rotate(given("refused.example.com"));
    assert!(refused.as_ref().is_err_and(support::is_undone), "{refused:?}");
    assert_eq!(
        (key_name(&world).as_str(), world.host.signing_key()),
        ("key.example.com", 0)
    );
    is_open(&world, "refused");
    let rotated = running.rotate(given("new.example.com")).expect("rotated");
    assert_eq!((key_name(&world).as_str(), rotated.still.len()), ("new.example.com", 0));
    // Without one the rest changes, and the person reads what is left; no recovery key is asked (NET-2.9).
    let rotated = running.rotate(Order::default()).expect("rotated");
    assert_eq!(rotated.still, [StillToChange::DomainPermission]);
    assert_eq!(world.host.signing_key(), 2);
    assert_eq!(world.held().authority.intermediate, 0);
}

#[test]
fn sec_5_1_a_company_provider_keeps_its_clients_and_the_person_reads_it() {
    let mut world = World::new("company");
    world.with_provider = false;
    let running = world.start();
    let rotated = running.rotate(order(&world, false)).expect("rotated");
    assert_eq!(rotated.still, [StillToChange::CompanyClients]);
    assert_eq!((world.host.signing_key(), world.sessions()), (0, 1));
    assert!(world.held().authority.intermediate > 0 && world.helper_keys().has_waiting());
}

#[test]
fn bkp_2_6_case_14b_the_check_code_is_a_notice_until_its_sheet_is_kept_and_then_signs_the_next_backup() {
    let world = World::new("sheet");
    let running = world.start();
    let (missing, solved) = (
        Change::Found(Cause::CheckCodeNotKept),
        Change::Solved(Cause::CheckCodeNotKept),
    );
    assert_eq!(running.rotations.look(), std::slice::from_ref(&solved));
    let earlier = running
        .backups
        .make(&running.engine, Actor::ORNIS)
        .expect("a backup")
        .check_code;
    let rotated = running.rotate(order(&world, false)).expect("rotated");
    assert_eq!(rotated.changes, std::slice::from_ref(&missing));
    // The page is closed: the next start shows it again, with the same code.
    drop(running);
    let running = world.start();
    assert_eq!(running.rotations.look(), [missing]);
    let make = || {
        world.computer.clock.advance(support::rotating::backups::DAY);
        running
            .backups
            .make(&running.engine, Actor::ORNIS)
            .expect("a backup")
            .check_code
    };
    assert_eq!(make(), earlier);
    assert_eq!(
        running.rotations.keep_check_code("00"),
        None,
        "the code of another sheet"
    );
    let code = rotated.check_code.expect("a check code");
    assert_eq!(running.rotations.keep_check_code(&code), Some(vec![solved]));
    assert_eq!(make(), Some(code));
    assert!(!world.helper_keys().has_waiting(), "both are in force");
    assert_eq!(running.backups.test(None), Ok(()));
    let kept = running.backups.doors.kept.now();
    let codes: Vec<&String> = kept
        .backups
        .iter()
        .filter_map(|backup| backup.check_code.as_ref())
        .collect();
    assert_eq!(codes.len(), 3, "each names the sheet of its time");
    assert_eq!(codes.iter().collect::<BTreeSet<_>>().len(), 2);
}

/// The first backup after a rotation, with a fault at every call: the last good one that is left opens in this computer, also
/// after the next start and after another rotation.
#[test]
fn bkp_2_6_case_14d_a_backup_that_fails_after_a_rotation_never_takes_the_keys_of_the_one_that_is_left() {
    std::thread::scope(|scope| {
        for fault in Broken::ALL {
            scope.spawn(move || first_backup_with(fault));
        }
    });
}

fn first_backup_with(fault: Broken) {
    let mut undone = 0;
    for call in 0..400 {
        let world = World::new(&format!("backup-{fault:?}"));
        let running = world.start();
        running
            .backups
            .make(&running.engine, Actor::ORNIS)
            .expect("the earlier one");
        let code = running.rotate(order(&world, false)).expect("rotated").check_code;
        let code = code.expect("a check code");
        assert!(running.rotations.keep_check_code(&code).is_some());
        world.computer.clock.advance(support::rotating::backups::DAY);
        let calls = world.faults.calls();
        world.faults.at(call, fault);
        let made = running.backups.make(&running.engine, Actor::ORNIS);
        let is_over = world.faults.calls() - calls <= call;
        let context = format!("{fault:?} at the call {call}: {made:?}");
        world.faults.start_again();
        drop(running);
        world.computer.state.start_again();
        let running = world.start();
        running.engine.recover(&running.backups).expect("settled");
        running.backups.doors.start_paused();
        running.backups.end_the_last();
        let last = running.backups.doors.kept.now().last_good().cloned().expect("one");
        undone += usize::from(last.check_code.as_ref() != Some(&code));
        assert_eq!(running.backups.test(None), Ok(()), "{context}");
        running.rotate(order(&world, false)).expect("another rotation");
        assert_eq!(running.backups.test(None), Ok(()), "{context}, after another rotation");
        if is_over {
            break;
        }
    }
    assert!(undone > 5, "{fault:?}: {undone}");
}

#[test]
fn sec_2_2_and_eng_1_15_no_key_of_a_rotation_is_in_a_log_a_file_or_an_error() {
    let world = World::new("shown");
    let running = world.start();
    let typed = world.typed();
    let rotated = running.rotate(order(&world, true)).expect("rotated");
    let held = world.held();
    let mut said = format!("{rotated:?}{:?}", world.log.lines());
    for name in ["record.jsonl", "backups.json", "notices.json", "task.json"] {
        let content = support::rotating::backups::read(&world.computer.state, name).unwrap_or_default();
        said.push_str(&String::from_utf8_lossy(&content));
    }
    for secret in held.secrets.values().map(String::as_str).chain([typed.as_str()]) {
        assert!(!said.contains(secret));
    }
    assert!(
        !format!(
            "{:?}",
            Ask::MakeRecoveryKey {
                recovery: Some(typed.clone())
            }
        )
        .contains(typed.as_str())
    );
}

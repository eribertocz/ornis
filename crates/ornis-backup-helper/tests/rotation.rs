//! New keys of the backups (BKP-2.6, BKP-2.11, SEC-5.1): what makes them, when they count, and what nobody can do alone.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::{BackupError, Opener, RecoveryKey, Signer, read_backup};
use ornis_durable::Fault;
use serde_json::{Value, json};
use support::{OTHER_TASK, Pipe, TASK, World};

const MINUTE: i64 = 60;

fn make(world: &World, typed: Option<&str>) -> Value {
    world.ask(&json!({ "kind": "make-recovery-key", "recovery": typed }))
}

fn of(answer: &Value) -> (&str, Option<&str>) {
    (answer["outcome"].as_str().expect("an outcome"), answer["code"].as_str())
}

fn describe(world: &World) -> Value {
    world.ask(&json!({ "kind": "describe" }))
}

fn confirm(world: &World) {
    assert_eq!(world.ask(&json!({ "kind": "confirm-recovery-key" }))["outcome"], "done");
}

fn allow(world: &World) -> Value {
    world.administrator(&json!({ "kind": "allow-new-recovery-key" }))
}

fn key_of(answer: &Value) -> RecoveryKey {
    RecoveryKey::parse(answer["recovery_key"].as_str().expect("a key")).expect("a key")
}

/// A key signs nothing before the updater recorded it (PRC-5.2, operation 12).
#[test]
fn prc_5_2_operation_12_a_signing_key_signs_nothing_before_the_updater_recorded_it() {
    use std::sync::atomic::Ordering;
    let world = World::new();
    let recorded = || world.updater().signing_keys().expect("read");
    world.is_updater_silent.store(true, Ordering::SeqCst);
    let _key = world.first_key();
    assert_eq!(recorded(), Vec::<String>::new());
    let refused = world.ask(&json!({ "kind": "backup" }));
    assert_eq!(
        (&refused["outcome"], &refused["reason"]),
        (&json!("failed"), &json!("unrecorded"))
    );
    // The next start asks again.
    let world = world.start_again();
    let first = signers(&world)[0].fingerprint().to_hex();
    assert_eq!(
        world.updater().signing_keys().expect("read"),
        std::slice::from_ref(&first)
    );
    let refused = world.ask(&json!({ "kind": "backup" }));
    assert_ne!(refused["reason"], json!("unrecorded"), "it signs now: {refused}");
    // One of a rotation is recorded when it is made, before its sheet is kept.
    let made = world.ask(&json!({ "kind": "make-computer-keys" }));
    let waiting = made["waiting_fingerprint"].as_str().expect("a check code").to_owned();
    assert_eq!(world.updater().signing_keys().expect("read"), [first, waiting]);
}

/// The check code of who signs now, which is that of the next backup first.
fn signers(world: &World) -> Vec<Signer> {
    let keys = support::kept_on(&world.kept).keys().expect("read").expect("keys");
    keys.signings.iter().map(|key| key.signer()).collect()
}

fn check(world: &World, backup: &[u8]) -> Value {
    let mut pipe = Pipe {
        gives: backup.to_vec(),
        ..Pipe::default()
    };
    world.ask_as(TASK, &json!({ "kind": "check", "recovery": null }), &mut pipe)
}

fn rotate(world: &World, task: &str) -> Value {
    let made = world.ask_as(task, &json!({ "kind": "make-computer-keys" }), &mut Pipe::default());
    assert_eq!(made["outcome"], "done", "{made}");
    made
}

/// `ornis` keeps the backup that has this `answer`.
fn settle(world: &World, answer: &Value) {
    let asked = json!({ "kind": "settle-computer-keys", "backup": answer["instant"] });
    assert_eq!(world.ask(&asked)["outcome"], "done");
}

fn keep_sheet(world: &World, code: &Value) -> Value {
    world.ask(&json!({ "kind": "keep-check-code", "fingerprint": code }))
}

#[test]
fn bkp_2_11_case_15c_a_new_recovery_key_needs_the_one_in_use_or_an_administrator_of_the_computer() {
    let world = World::new();
    let first = world.first_key();
    let before = world.kept_text();
    let other = RecoveryKey::generate().expose().to_string();
    assert_eq!(of(&make(&world, Some(&other))), ("refused", Some("ORN_BKP_KEY_WRONG")));
    assert_eq!(of(&make(&world, Some(""))), ("refused", Some("ORN_BKP_KEY_WRONG")));
    assert_eq!(make(&world, None)["reason"], "confirmed");
    // `ornis` cannot allow it to itself.
    let own = world.ask(&json!({ "kind": "allow-new-recovery-key" }));
    assert_eq!(
        (own["outcome"].as_str(), own["reason"].as_str()),
        (Some("refused"), Some("wrong-caller"))
    );
    assert_eq!(world.kept_text(), before, "nothing changed");
    // As a person types it.
    let typed = first.expose().to_lowercase().replace('-', " -");
    let made = make(&world, Some(&typed));
    assert_eq!(made["allowed_by"], "key", "{:?}", made["reason"]);
    confirm(&world);
    let second = key_of(&made);
    assert_eq!(describe(&world)["recipient"], second.recipient().to_string());
    assert_eq!(allow(&world)["outcome"], "done");
    assert_eq!(describe(&world)["is_allowed"], true);
    assert_eq!(make(&world, None)["allowed_by"], "administrator");
}

#[test]
fn bkp_2_11_an_administrator_asks_for_that_alone_and_not_before_there_is_a_key() {
    let world = World::new();
    assert_eq!(allow(&world)["reason"], "no-recovery-key");
    let _made = make(&world, None);
    assert_eq!(allow(&world)["reason"], "no-recovery-key", "nobody confirmed it yet");
    confirm(&world);
    for kind in [
        "describe",
        "backup",
        "clear",
        "confirm-recovery-key",
        "make-computer-keys",
    ] {
        assert_eq!(
            world.administrator(&json!({ "kind": kind }))["reason"],
            "wrong-caller",
            "{kind}"
        );
    }
    assert_eq!(allow(&world)["outcome"], "done");
    let lines = format!("{:?}", world.log.lines());
    assert!(lines.contains("allow-new-recovery-key"), "it leaves a line in the log");
}

#[test]
fn bkp_2_11_case_15d_one_permission_is_for_one_key_and_for_15_minutes() {
    let world = World::new();
    let _first = world.first_key();
    allow(&world);
    // Until a person confirms one, the same permission makes another, which replaces the one that waits.
    let one = make(&world, None);
    let two = make(&world, None);
    assert_ne!(one["recovery_key"], two["recovery_key"]);
    confirm(&world);
    assert_eq!(describe(&world)["recipient"], key_of(&two).recipient().to_string());
    assert_eq!(make(&world, None)["reason"], "confirmed", "only the first");
    allow(&world);
    world.clock.forward(15 * MINUTE + 1);
    assert_eq!(make(&world, None)["reason"], "confirmed");
    // The file has it: a helper that starts again reads the same.
    allow(&world);
    world.clock.forward(14 * MINUTE);
    world.helper.start().expect("started");
    assert_eq!(make(&world, None)["outcome"], "done");
    // A clock that goes back lengthens nothing.
    allow(&world);
    world.clock.back(60 * MINUTE);
    assert_eq!(make(&world, None)["reason"], "confirmed");
}

#[test]
fn bkp_2_11_case_15e_the_key_that_waits_changes_nothing_until_a_person_confirms_it() {
    let world = World::new();
    let first = world.first_key();
    let in_use = describe(&world)["recipient"].clone();
    let made = make(&world, Some(&first.expose()));
    assert_eq!(made["recipient"], in_use);
    let (backup, answer) = world.backup();
    assert_eq!(answer["recipient"], in_use);
    world.read(&backup, &first);
    assert_eq!(world.ask(&json!({ "kind": "forget-recovery-key" }))["outcome"], "done");
    assert!(describe(&world).get("waiting_recipient").is_none());
    confirm(&world);
    assert_eq!(
        describe(&world)["recipient"],
        in_use,
        "what was forgotten is not confirmed"
    );
    // Confirmed, the next backup is for the new one alone, and the earlier one still opens with its own.
    let second = key_of(&make(&world, Some(&first.expose())));
    confirm(&world);
    confirm(&world);
    let (next, _) = world.backup();
    world.read(&next, &second);
    world.read(&backup, &first);
    let refused = read_backup(&next[..], &[Opener::Recovery(&first)], &signers(&world));
    assert_eq!(refused, Err(BackupError::Key));
}

#[test]
fn bkp_2_6_case_14b_the_new_signing_key_waits_until_its_sheet_is_kept() {
    let world = World::new();
    let key = world.first_key();
    let earlier = describe(&world)["fingerprint"].clone();
    let before = world.signer();
    let made = rotate(&world, OTHER_TASK);
    let new = made["waiting_fingerprint"].clone();
    assert_ne!(new, earlier);
    assert_eq!(
        (&made["fingerprint"], &made["is_sheet_kept"]),
        (&earlier, &json!(false))
    );
    let (backup, answer) = world.backup();
    assert_eq!(answer["fingerprint"], earlier, "nobody said that the sheet is kept");
    assert_eq!(check(&world, &backup)["outcome"], "done");
    settle(&world, &answer);
    assert_eq!(describe(&world)["waiting_fingerprint"], new);
    // The sheet of another rotation is not the one that waits.
    assert_eq!(keep_sheet(&world, &earlier)["outcome"], "refused");
    assert_eq!(keep_sheet(&world, &new)["outcome"], "done");
    let (next, answer) = world.backup();
    assert_eq!(answer["fingerprint"], new);
    assert_eq!(check(&world, &next)["outcome"], "done");
    settle(&world, &answer);
    let told = describe(&world);
    assert_eq!(told["fingerprint"], new);
    assert!(told.get("waiting_fingerprint").is_none());
    // The one of before still opens with the recovery key, and is checked with the sheet of its time.
    let with = |signer: &Signer, bytes: &[u8]| read_backup(bytes, &[Opener::Recovery(&key)], &[*signer]).map(drop);
    assert_eq!(with(&before, &backup), Ok(()));
    assert_eq!(with(&before, &next), Err(BackupError::Signature));
    assert_eq!(with(&world.signer(), &next), Ok(()));
}

#[test]
fn bkp_2_6_case_14d_and_sec_5_3_an_earlier_key_is_forgotten_only_after_a_whole_backup_of_the_new_one() {
    let world = World::new();
    let _key = world.first_key();
    let (old, of_old) = world.backup();
    world.clock.forward(24 * 60 * MINUTE);
    let before = world.kept_text();
    let made = rotate(&world, OTHER_TASK);
    keep_sheet(&world, &made["waiting_fingerprint"]);
    // `ornis` says that a backup was right, and none was.
    settle(&world, &of_old);
    assert_eq!(
        check(&world, &old)["outcome"],
        "done",
        "the earlier keys are still there"
    );
    settle(&world, &of_old);
    let (new, of_new) = world.backup();
    let cut = check(&world, &new[..new.len() - 40]);
    assert_eq!(cut["outcome"], "failed");
    settle(&world, &of_old);
    assert_eq!(check(&world, &old)["outcome"], "done");
    // It is right, and until it has its name the one of before is the last good one.
    assert_eq!(check(&world, &new)["outcome"], "done");
    assert_eq!(check(&world, &old)["outcome"], "done");
    // A cut undid it: what `ornis` still keeps is the one of before, which proves no new key.
    settle(&world, &of_old);
    assert_eq!(check(&world, &old)["outcome"], "done");
    settle(&world, &of_new);
    assert_eq!(check(&world, &new)["outcome"], "done");
    assert_eq!(check(&world, &old)["code"], "ORN_BKP_KEY_WRONG");
    let earlier: Value = serde_json::from_str(&before).expect("JSON");
    for name in ["installation_key", "signing_key"] {
        assert!(
            !world.kept_text().contains(earlier[name].as_str().expect("a key")),
            "{name}"
        );
    }
}

#[test]
fn sec_5_3_the_same_task_makes_the_keys_of_the_computer_once_and_another_one_makes_others() {
    let world = World::new();
    let _key = world.first_key();
    let first = rotate(&world, OTHER_TASK);
    assert_eq!(
        rotate(&world, OTHER_TASK)["waiting_fingerprint"],
        first["waiting_fingerprint"]
    );
    // The last good backup is of the key that waited, and stays readable after another rotation.
    keep_sheet(&world, &first["waiting_fingerprint"]);
    let (backup, answer) = world.backup();
    assert_eq!(check(&world, &backup)["outcome"], "done");
    settle(&world, &answer);
    let second = rotate(&world, "0f0e0d0c0b0a09080706050403020100");
    assert_ne!(second["waiting_fingerprint"], first["waiting_fingerprint"]);
    assert_eq!(second["fingerprint"], first["waiting_fingerprint"]);
    assert_eq!(check(&world, &backup)["outcome"], "done");
}

#[test]
fn prc_5_6_no_answer_of_a_rotation_holds_a_key_but_the_recovery_key_that_was_asked() {
    let world = World::new();
    let first = world.first_key();
    let mut answers = vec![rotate(&world, OTHER_TASK), describe(&world)];
    let made = make(&world, Some(&first.expose()));
    answers.push(describe(&world));
    confirm(&world);
    let kept: Value = serde_json::from_str(&world.kept_text()).expect("JSON");
    let keys = [
        &kept["installation_key"],
        &kept["signing_key"],
        &kept["waiting"]["installation"]["key"],
        &kept["waiting"]["signing"]["key"],
        &made["recovery_key"],
    ];
    let said = format!("{answers:?}{:?}", world.log.lines());
    for key in keys {
        assert!(!said.contains(key.as_str().expect("a key")));
    }
    assert!(!said.contains(first.expose().as_str()) && !world.kept_text().contains(first.expose().as_str()));
    assert!(
        !world
            .kept_text()
            .contains(made["recovery_key"].as_str().expect("a key"))
    );
}

#[test]
fn arc_4_4_a_write_that_fails_leaves_the_keys_as_they_were_or_as_they_are_now() {
    let kinds = ["make-computer-keys", "make-recovery-key", "confirm-recovery-key"];
    // A replacement is a write and a change of name.
    for (kind, call) in kinds.into_iter().flat_map(|kind| [(kind, 0), (kind, 1)]) {
        let world = World::new();
        let first = world.first_key();
        if kind == "confirm-recovery-key" {
            make(&world, Some(&first.expose()));
        }
        let before = world.kept_text();
        world.kept.fault_at(call, Fault::RefuseAfter(0));
        let operation = match kind {
            "make-recovery-key" => json!({ "kind": kind, "recovery": first.expose().as_str() }),
            _ => json!({ "kind": kind }),
        };
        let answer = world.ask(&operation);
        assert_eq!(
            (answer["outcome"].as_str(), answer["reason"].as_str()),
            (Some("failed"), Some("kept")),
            "{kind}"
        );
        assert!(
            answer.get("recovery_key").is_none(),
            "a key that is not kept is given to nobody"
        );
        world.kept.work_again();
        assert_eq!(world.kept_text(), before, "{kind}");
    }
}

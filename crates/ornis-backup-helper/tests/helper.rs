//! What the helper gives and what it refuses (PRC-5.6, BKP-1.3, BKP-3.1), against folders in memory.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::Method;
use ornis_backup_helper::Thing;
use ornis_module::Owner;
use ornis_updater_files::AddressRecord;
use serde_json::{Value, json};
use support::{ACCIPITER, CEYX, OTHER_TASK, Pipe, TASK, World, paths, updater_files};

/// Whether `bytes` holds `text` anywhere.
fn holds(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|part| part == text.as_bytes())
}

#[test]
fn bkp_1_3_and_prc_5_6_a_backup_holds_every_part_and_nothing_of_the_task_that_makes_it() {
    let world = World::new();
    let key = world.first_key();
    let (bytes, answer) = world.backup();
    assert_eq!(answer["outcome"], "done", "{answer}");
    assert_eq!(answer["instant"], "2026-12-26T07:30:00Z");
    let checked = world.read(&bytes, &key);
    let manifest = checked.manifest();
    assert_eq!(
        (manifest.installation.as_str(), manifest.row.as_str()),
        ("acme", "0.3.0")
    );
    let names: Vec<&str> = manifest.parts.iter().map(|part| part.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "ornis",
            "record",
            "authority",
            "secrets",
            "provider",
            "menura",
            "accipiter",
            "ceyx"
        ]
    );
    assert_eq!(
        paths(manifest, "ornis"),
        ["configuration/ornis.toml", "state/people.json"]
    );
    assert_eq!(paths(manifest, "record"), ["record-head.json", "record.jsonl"]);
    // Of the copy, and not of the file that grows (BKP-1.11).
    let record = manifest.part("record").expect("a part");
    let sizes: Vec<u64> = record.files.iter().map(|file| file.bytes).collect();
    assert_eq!(sizes, ["its head".len() as u64, "the copy".len() as u64]);
    assert_eq!(paths(manifest, "authority"), ["root-key.age", "root.pem"]);
    assert_eq!(
        paths(manifest, "secrets"),
        [
            "accipiter/session.key",
            "backup-helper/keys.json",
            "issuing-helper/authority.json",
            "ornis/login-codes.json"
        ]
    );
    assert_eq!(paths(manifest, "provider"), Vec::<&str>::new());
    assert_eq!(paths(manifest, "accipiter"), ["audit.db"]);
    let part = |name| manifest.part(name).expect("a part");
    assert_eq!(
        (part("ceyx").method, part("ceyx").version.as_str()),
        (Method::StoppedCopy, "0.9.0")
    );
    assert_eq!((part("menura").method, part("menura").files.len()), (Method::None, 0));
}

#[test]
fn dlv_10_7_a_stopped_copy_has_one_folder_for_each_durable_place_also_for_an_empty_one() {
    let world = World::new();
    let key = world.first_key();
    let (bytes, _) = world.backup();
    let checked = world.read(&bytes, &key);
    assert_eq!(
        paths(checked.manifest(), "ceyx"),
        [
            "boards/a.txt",
            "boards/a/b.txt",
            "boards/none/",
            "empty/",
            "own/ceyx.toml"
        ]
    );
    let exchange = world.layout.exchange(CEYX);
    assert!(!world.places.is_closed(&exchange), "its module verifies it there");
}

#[test]
fn prc_5_6_case_25_and_sec_2_3_nothing_that_ornis_receives_holds_a_secret() {
    let world = World::new();
    let key = world.first_key();
    let (bytes, answer) = world.backup();
    let kept: Value = serde_json::from_str(&world.kept_text()).expect("JSON");
    let own = ["installation_key", "signing_key"].map(|name| kept[name].as_str().expect("a key").to_owned());
    let recovery = key.expose().to_string();
    let mut received = vec![bytes, answer.to_string().into_bytes()];
    for kind in [
        "describe",
        "measure",
        "confirm-recovery-key",
        "clear",
        "forget-recovery-key",
    ] {
        received.push(world.ask(&json!({ "kind": kind })).to_string().into_bytes());
    }
    received.push(format!("{:?}", world.log.lines()).into_bytes());
    let secrets = ["SECRET-OF", "THE SEALED KEY", "THE ROOT", &own[0], &own[1], &recovery];
    for secret in secrets {
        assert!(received.iter().all(|bytes| !holds(bytes, secret)), "{secret}");
    }
    assert!(
        !world.kept_text().contains(&recovery),
        "the recovery key is kept nowhere"
    );
}

#[test]
fn bkp_2_8_case_6h_the_recovery_key_is_given_once_and_replaced_only_until_a_person_confirms_it() {
    let world = World::new();
    let ask = |kind: &str| match kind {
        "make-recovery-key" => world.ask(&json!({ "kind": kind, "recovery": null })),
        _ => world.ask(&json!({ "kind": kind })),
    };
    let refused = |answer: &Value| (answer["outcome"].clone(), answer["reason"].clone());
    assert_eq!(ask("describe")["is_confirmed"], false);
    assert_eq!(
        refused(&ask("confirm-recovery-key")),
        (json!("refused"), json!("no-recovery-key"))
    );
    let first = ask("make-recovery-key");
    assert!(
        first["recovery_key"]
            .as_str()
            .is_some_and(|key| key.starts_with("AGE-SECRET-KEY-PQ-1"))
    );
    // No backup before the person has it, and the page was closed meanwhile: another one.
    assert_eq!(refused(&ask("backup")), (json!("refused"), json!("no-recovery-key")));
    let second = ask("make-recovery-key");
    assert_ne!(second["recovery_key"], first["recovery_key"]);
    assert_eq!(
        second["fingerprint"], first["fingerprint"],
        "the sheet has the same check code"
    );
    ask("confirm-recovery-key");
    assert_eq!(
        refused(&ask("make-recovery-key")),
        (json!("refused"), json!("confirmed"))
    );
    let told = ask("describe");
    assert_eq!(
        (&told["is_confirmed"], &told["fingerprint"]),
        (&json!(true), &first["fingerprint"])
    );
    assert!(told.get("recovery_key").is_none());
}

#[test]
fn prc_5_6_case_15_what_is_hostile_in_a_place_makes_the_backup_fail_naming_it() {
    let boards = |world: &World| world.layout.state(CEYX).join("boards");
    for (path, item, reason) in [
        ("a/link", "boards/a/link", "content"),
        (r"..\..\x", r"boards/..\..\x", "name"),
        ("a:b", "boards/a:b", "name"),
        ("CON", "boards/CON", "name"),
        ("A.txt", "boards/a.txt", "name"),
    ] {
        let world = World::new();
        let key = world.first_key();
        let thing = if reason == "content" {
            Thing::Hostile
        } else {
            Thing::File(vec![])
        };
        world.places.put(&boards(&world), path, thing);
        let answer = world.ask(&json!({ "kind": "copy", "module": "ceyx" }));
        assert_eq!(
            (&answer["outcome"], &answer["reason"]),
            (&json!("failed"), &json!(reason)),
            "{path}"
        );
        assert_eq!(answer["code"], "ORN_BKP_INCOMPLETE");
        let named = answer["item"].as_str().expect("the file");
        assert!(item.ends_with(named), "{named}");
        assert!(
            world.places.held(&world.layout.exchange(CEYX)).is_empty(),
            "nothing is left"
        );
        // Without its copy, the backup does not go on as if the module had nothing.
        let (_, answer) = world.backup_only();
        assert_eq!(
            (&answer["outcome"], &answer["item"]),
            (&json!("failed"), &json!("ceyx"))
        );
        drop(key);
    }
    // In what a command wrote, and in the secrets.
    for folder in [
        |world: &World| world.layout.exchange(ACCIPITER),
        |world: &World| world.layout.secrets(ACCIPITER),
    ] {
        let world = World::new();
        let _key = world.first_key();
        world.places.put(&folder(&world), "link", Thing::Hostile);
        let (_, answer) = world.backup();
        assert_eq!(
            (&answer["reason"], &answer["item"]),
            (&json!("content"), &json!("link"))
        );
    }
}

#[test]
fn prc_5_6_nothing_is_taken_from_who_calls_that_the_helper_sees_by_itself() {
    let world = World::new();
    let refused = |operation: Value| world.ask(&operation)["reason"].clone();
    // A module that is not installed, one that is not copied so, and what is none.
    for module in [
        "mergus",
        "accipiter",
        "menura",
        "ornis",
        "issuing-helper",
        "../ceyx",
        "",
    ] {
        assert_eq!(
            refused(json!({ "kind": "copy", "module": module })),
            "unknown",
            "{module}"
        );
    }
    for module in ["mergus", "provider", "backup-helper", "../ceyx"] {
        assert_eq!(
            refused(json!({ "kind": "empty", "module": module })),
            "unknown",
            "{module}"
        );
    }
    let nameless = updater_files();
    nameless.write_address(&AddressRecord::default()).expect("kept");
    let world = World::with(support::sheets(), nameless, 0);
    let _key = world.first_key();
    assert_eq!(world.backup().1["reason"], "no-address");
    let bare = ornis_updater_files::Kept::new(std::sync::Arc::new(ornis_durable::SimulatedDisk::new()));
    let world = World::with(support::sheets(), bare, 0);
    assert_eq!(world.ask(&json!({ "kind": "measure" }))["reason"], "row");
}

#[test]
fn bkp_1_3_when_who_receives_it_leaves_the_backup_ends() {
    let world = World::new();
    let _key = world.first_key();
    let mut pipe = Pipe {
        leaves_after: Some(100),
        ..Pipe::default()
    };
    world.ask(&json!({ "kind": "copy", "module": "ceyx" }));
    let answer = world.ask_as(TASK, &json!({ "kind": "backup" }), &mut pipe);
    assert_eq!(
        (&answer["outcome"], &answer["reason"]),
        (&json!("failed"), &json!("system"))
    );
}

/// `check` or `open` of `backup` by `task`.
fn read(world: &World, task: &str, kind: &str, backup: &[u8], recovery: Option<&str>) -> Value {
    let mut pipe = Pipe {
        gives: backup.to_vec(),
        ..Pipe::default()
    };
    world.ask_as(task, &json!({ "kind": kind, "recovery": recovery }), &mut pipe)
}

#[test]
fn bkp_3_1_the_test_puts_each_part_where_only_its_module_verifies_it_and_touches_nothing_else() {
    let world = World::new();
    let key = world.first_key();
    let (backup, _) = world.backup();
    world.ask(&json!({ "kind": "clear" }));
    let state = world.layout.state(CEYX).join("boards");
    let before = world.places.held(&state);
    let checked = read(&world, TASK, "check", &backup, None);
    assert_eq!(checked["outcome"], "done", "{checked}");
    assert_eq!(checked["modules"], json!(["accipiter", "ceyx"]));
    assert!(
        world.places.held(&world.layout.exchange(CEYX)).is_empty(),
        "the first reading writes nothing"
    );
    assert_eq!(read(&world, TASK, "open", &backup, None)["outcome"], "done");
    let opened = world.places.held(&world.layout.exchange(CEYX));
    let files: Vec<&str> = opened.keys().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "boards/a.txt",
            "boards/a/b.txt",
            "boards/none",
            "empty",
            "own/ceyx.toml"
        ]
    );
    assert_eq!(opened["boards/a/b.txt"], Thing::File(b"board".to_vec()));
    assert!(!world.places.is_closed(&world.layout.exchange(CEYX)));
    assert_eq!(world.places.held(&state), before);
    let secrets = world.places.held(&world.layout.secrets(ACCIPITER));
    assert_eq!(secrets.len(), 1, "no secret of the backup is written anywhere");
    assert_eq!(world.ask(&json!({ "kind": "clear" }))["outcome"], "done");
    assert!(world.places.held(&world.layout.exchange(CEYX)).is_empty());
    // The same with the key that a person typed, as it is written on the sheet (BKP-3.2).
    let text = key.expose().to_lowercase();
    let typed: Vec<&str> = (0..text.len())
        .step_by(4)
        .map(|start| &text[start..text.len().min(start + 4)])
        .collect();
    let typed = typed.join(" ");
    assert_eq!(read(&world, TASK, "check", &backup, Some(&typed))["outcome"], "done");
    let other = ornis_backup::RecoveryKey::generate().expose().to_string();
    for wrong in [other.as_str(), "AGE-SECRET-KEY-1ABC", ""] {
        let answer = read(&world, TASK, "check", &backup, Some(wrong));
        assert_eq!(
            (&answer["reason"], &answer["code"]),
            (&json!("key"), &json!("ORN_BKP_KEY_WRONG"))
        );
    }
}

#[test]
fn prc_5_6_case_22d_a_backup_signed_by_another_is_refused_and_nothing_is_written() {
    let (world, other) = (World::new(), World::with(support::sheets(), updater_files(), 100));
    let (_, other_key) = (world.first_key(), other.first_key());
    let (foreign, _) = other.backup();
    world.ask(&json!({ "kind": "clear" }));
    let answer = read(&world, TASK, "check", &foreign, None);
    assert_eq!(answer["code"], "ORN_BKP_KEY_WRONG");
    // Also when the caller has a key that opens it.
    let answer = read(&world, TASK, "check", &foreign, Some(&other_key.expose()));
    assert_eq!(
        (&answer["outcome"], &answer["code"]),
        (&json!("refused"), &json!("ORN_BKP_SIGNATURE_INVALID"))
    );
    assert_eq!(
        read(&world, TASK, "open", &foreign, Some(&other_key.expose()))["reason"],
        "not-checked"
    );
    assert!(world.places.held(&world.layout.exchange(CEYX)).is_empty());
}

#[test]
fn bkp_3_1_only_the_backup_that_the_same_task_checked_is_opened_and_another_one_leaves_nothing() {
    let world = World::new();
    let _key = world.first_key();
    let (first, _) = world.backup();
    world.places.put(
        &world.layout.exchange(ACCIPITER),
        "audit.db",
        Thing::File(b"another day".to_vec()),
    );
    let (second, _) = world.backup_only();
    world.ask(&json!({ "kind": "clear" }));
    assert_eq!(read(&world, TASK, "open", &first, None)["reason"], "not-checked");
    assert_eq!(read(&world, TASK, "check", &first, None)["outcome"], "done");
    assert_eq!(read(&world, OTHER_TASK, "open", &first, None)["reason"], "not-checked");
    // Its caller gives another good backup, a cut one and nothing the second time.
    for (other, reason) in [
        (&second[..], "checksum"),
        (&first[..first.len() - 9], "format"),
        (&[], "format"),
    ] {
        let answer = read(&world, TASK, "open", other, None);
        assert_eq!(
            (&answer["outcome"], &answer["reason"]),
            (&json!("failed"), &json!(reason))
        );
        for owner in [ACCIPITER, CEYX] {
            let exchange = world.layout.exchange(owner);
            assert!(world.places.held(&exchange).is_empty() && !world.places.is_closed(&exchange));
        }
    }
    assert_eq!(read(&world, TASK, "open", &first, None)["outcome"], "done");
}

#[test]
fn arc_4_4_a_disk_that_fails_or_fills_up_at_any_call_leaves_no_copy() {
    let whole = World::new();
    let _key = whole.first_key();
    let (backup, _) = whole.backup();
    whole.ask(&json!({ "kind": "clear" }));
    assert_eq!(read(&whole, TASK, "check", &backup, None)["outcome"], "done");
    let mut failures = 0;
    for call in 0..100 {
        whole.places.fail_after(call);
        let answer = read(&whole, TASK, "open", &backup, None);
        if answer["outcome"] == "done" {
            break;
        }
        failures += 1;
        for owner in [ACCIPITER, CEYX] {
            let exchange = whole.layout.exchange(owner);
            assert!(whole.places.held(&exchange).is_empty(), "the call {call}");
        }
    }
    assert!(failures > 5, "{failures}");
    whole.ask(&json!({ "kind": "clear" }));
    whole.places.fail_after(usize::MAX);
    whole.places.fill_up_after(8);
    let answer = whole.ask(&json!({ "kind": "copy", "module": "ceyx" }));
    assert_eq!(
        (&answer["outcome"], &answer["reason"]),
        (&json!("failed"), &json!("system"))
    );
    assert!(whole.places.held(&whole.layout.exchange(CEYX)).is_empty());
}

#[test]
fn prc_5_9_case_19f_the_exchange_folders_are_empty_after_each_start() {
    let world = World::new();
    world.places.put(&world.layout.exchange(CEYX), "link", Thing::Hostile);
    world.helper.start().expect("started");
    for owner in [ACCIPITER, CEYX, Owner::Module(ornis_findings::Module::Menura)] {
        assert!(world.places.held(&world.layout.exchange(owner)).is_empty());
    }
}

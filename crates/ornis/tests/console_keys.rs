//! The keys, the pause and the last backup in the console (SEC-5, BKP-2.11, PRC-3, ADM-8): each reaches its own assistant.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis_durable::Disk;
use serde_json::{Value, json};
use support::{Bench, body};

/// No log line and no file of the state folder has `secret`.
fn is_nowhere(bench: &Bench, secret: &str) {
    assert!(!secret.is_empty());
    assert!(
        bench
            .log
            .lines()
            .iter()
            .all(|line| !format!("{line:?}").contains(secret))
    );
    let state = &bench.world.rotating.computer.state;
    for (name, _) in state.files().expect("files") {
        let content = state.read(&name).expect("read").unwrap_or_default();
        assert!(!String::from_utf8_lossy(&content).contains(secret), "{}", name.as_str());
    }
}

fn typed(bench: &Bench) -> String {
    bench.world.rotating.typed().to_string()
}

#[test]
fn sec_5_4_every_key_is_changed_after_a_confirmation_and_the_new_check_code_waits_for_its_sheet() {
    let bench = Bench::new("rotated");
    let mut eva = bench.enter("eva");
    let keys = bench.read(&eva, "/api/1/keys");
    assert_eq!(
        (&keys["needs_sheet"], &keys["new_code"], &keys["still"]),
        (&json!(true), &Value::Null, &json!([]))
    );
    assert!(
        keys["lost"]["command"]
            .as_str()
            .is_some_and(|command| command.ends_with("allow-new-recovery-key"))
    );
    let order = ("POST", "/api/1/keys/rotation");
    assert_eq!(
        bench
            .give(&eva, order, Some(json!({ "recovery": null, "with_root": false })))
            .status,
        400
    );
    let content = json!({ "recovery": typed(&bench), "with_root": false });
    let task = bench
        .give_confirmed((&mut eva, "eva"), order, Some(content))
        .expect_err("a task");
    let ended = bench.ended(&eva, &task);
    assert_eq!(
        (&ended["state"], &ended["kind"]),
        (&json!("finished"), &json!("keys")),
        "{ended}"
    );
    let steps = ended["steps"].as_array().expect("steps");
    assert!(steps.len() == 5 && steps.iter().all(|step| step["state"] == "done"));
    let code = bench.read(&eva, "/api/1/keys")["new_code"]["fingerprint"]
        .as_str()
        .expect("a code")
        .to_owned();
    assert_eq!(code.len(), 95);
    let keep = |code: &str| {
        bench
            .give(
                &eva,
                ("PUT", "/api/1/keys/check-code"),
                Some(json!({ "fingerprint": code })),
            )
            .status
    };
    assert_eq!(
        keep(&code.replace(':', "0").chars().take(95).collect::<String>()),
        404,
        "another code"
    );
    assert_eq!(
        (keep(&code), &bench.read(&eva, "/api/1/keys")["new_code"]),
        (204, &Value::Null)
    );
    is_nowhere(&bench, &typed(&bench));
}

#[test]
fn bkp_5_1_a_wrong_key_changes_nothing_and_the_task_says_it() {
    let bench = Bench::new("wrong-key");
    let mut eva = bench.enter("eva");
    let other = Bench::new("other-key");
    let content = json!({ "recovery": typed(&other), "with_root": false });
    let order = ("POST", "/api/1/keys/rotation");
    let since = bench.last_entry();
    let task = bench
        .give_confirmed((&mut eva, "eva"), order, Some(content))
        .expect_err("a task");
    let ended = bench.ended(&eva, &task);
    assert_eq!(
        (&ended["state"], &ended["problem"]["code"]),
        (&json!("failed"), &json!("ORN_BKP_KEY_WRONG")),
        "{ended}"
    );
    assert_eq!(bench.actions(since), Vec::<String>::new());
}

#[test]
fn bkp_2_11_case_15c_a_new_recovery_key_is_shown_once_and_is_in_force_with_its_group() {
    let bench = Bench::new("new-key");
    let mut eva = bench.enter("eva");
    let order = ("POST", "/api/1/keys/recovery");
    let refused = bench.give_confirmed((&mut eva, "eva"), order, Some(json!({ "recovery": null })));
    let refused = refused.expect("no task");
    assert_eq!(
        (
            &refused["state"],
            &refused["problem"]["code"],
            &refused["problem"]["text"]
        ),
        (
            &json!("refused"),
            &Value::Null,
            &json!("error.recovery-key-not-allowed")
        ),
        "nobody allowed it on the computer"
    );
    let content = Some(json!({ "recovery": typed(&bench) }));
    let given = bench
        .give_confirmed((&mut eva, "eva"), order, content)
        .expect("no task");
    let key = given["recovery_key"].clone();
    let groups: Vec<&str> = key["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let asked = usize::try_from(key["asked"].as_u64().expect("a number")).expect("small");
    let confirm = |browser: &support::Browser, group: &str| {
        bench.give(
            browser,
            ("POST", "/api/1/keys/recovery/confirmation"),
            Some(json!({ "group": group })),
        )
    };
    // Another session, of the same person too, neither puts it in force nor forgets it.
    let other = bench.enter("eva");
    assert_eq!(confirm(&other, groups[asked - 1]).status, 404);
    assert_eq!(bench.give(&other, ("DELETE", "/api/1/keys/recovery"), None).status, 404);
    let wrong = confirm(&eva, "????");
    assert_eq!(
        (wrong.status, &body(&wrong)["text"]),
        (409, &json!("error.recovery-key-group"))
    );
    let right = confirm(&eva, &groups[asked - 1].to_lowercase());
    assert_eq!((right.status, body(&right)), (200, json!({ "earlier_folders": [] })));
    assert_eq!(confirm(&eva, groups[asked - 1]).status, 404, "it is over");
    for group in groups.windows(3).map(<[&str]>::concat) {
        is_nowhere(&bench, &group);
    }
}

#[test]
fn bkp_2_11_a_new_key_that_nobody_confirms_is_forgotten() {
    let bench = Bench::new("forgotten-key");
    let mut eva = bench.enter("eva");
    let order = ("POST", "/api/1/keys/recovery");
    let content = Some(json!({ "recovery": typed(&bench) }));
    bench
        .give_confirmed((&mut eva, "eva"), order, content)
        .expect("no task");
    assert_eq!(bench.give(&eva, ("DELETE", "/api/1/keys/recovery"), None).status, 204);
    assert_eq!(bench.give(&eva, ("DELETE", "/api/1/keys/recovery"), None).status, 404);
    // Nor does it stay with a session that ended, or for longer than one without use lives.
    let has_one = || bench.world.rotating.helper_keys().has_waiting_recovery();
    let forget = || bench.behind.forget_late(|session| bench.console.lasts(session));
    for signs_out in [true, false] {
        let mut eva = bench.enter("eva");
        let content = Some(json!({ "recovery": typed(&bench) }));
        bench
            .give_confirmed((&mut eva, "eva"), order, content)
            .expect("no task");
        forget();
        assert!(has_one(), "it waits for its group");
        if signs_out {
            assert_eq!(bench.give(&eva, ("DELETE", "/api/1/session"), None).status, 204);
        } else {
            bench.clock.advance(ornis_console::WITHOUT_USE);
        }
        forget();
        assert!(!has_one(), "{signs_out}");
    }
}

#[test]
fn prc_3_2_a_pause_stops_the_services_until_a_person_resumes() {
    let bench = Bench::new("paused");
    let eva = bench.enter("eva");
    let since = bench.last_entry();
    let press = |method: &str| bench.give(&eva, (method, "/api/1/pause"), None).status;
    assert_eq!(press("PUT"), 204);
    let home = bench.read(&eva, "/api/1/installation");
    assert_eq!(home["paused"]["started_by"], json!({ "name": "eva", "you": true }));
    assert!(!bench.world.rotating.computer.stopped().is_empty());
    assert_eq!(press("PUT"), 204, "it is paused already");
    assert_eq!(press("DELETE"), 204);
    assert_eq!(bench.read(&eva, "/api/1/installation")["paused"], Value::Null);
    assert_eq!(bench.world.rotating.computer.stopped(), Vec::<String>::new());
    assert_eq!(bench.actions(since), ["paused", "resumed"]);
}

#[test]
fn adm_8_1_uninstalling_makes_the_last_backup_and_removes_nothing() {
    let bench = Bench::new("uninstalled");
    let mut eva = bench.enter("eva");
    let task = bench
        .give_confirmed((&mut eva, "eva"), ("POST", "/api/1/uninstall"), None)
        .expect_err("a task");
    // The others are told before anything is removed (ACS-3.7, case 17a).
    let asked = bench.read(&eva, "/api/1/record");
    let is_asked = |entry: &Value| (&entry["action"], &entry["name"]) == (&json!("uninstall.requested"), &json!("eva"));
    assert!(
        asked["entries"].as_array().expect("entries").iter().any(is_asked),
        "{asked}"
    );
    let ended = bench.ended(&eva, &task);
    assert_eq!(
        (&ended["state"], &ended["kind"], &ended["backup"]),
        (&json!("finished"), &json!("uninstall"), &Value::Null),
        "{ended}"
    );
    assert_eq!(
        ended["steps"],
        json!([{ "step": "backup", "state": "done", "parameters": {} }])
    );
    // The step that is left is done on that computer (ADM-8.1).
    let left = &ended["last_step"];
    // That of the installation, which is one of Linux wherever this runs.
    assert_eq!(left["system"], "linux", "{ended}");
    assert!(left["folder"]["place"].as_str().is_some_and(|place| !place.is_empty()));
    assert_eq!(
        bench.read(&eva, "/api/1/backups")["kept"].as_array().map(Vec::len),
        Some(1)
    );
}

/// The helper made it and then did not answer what its page needs: nobody has its groups, so nobody can confirm it.
#[test]
fn bkp_2_11_a_new_key_that_could_not_be_given_is_forgotten() {
    let bench = Bench::new("not-given");
    let mut eva = bench.enter("eva");
    let faults = bench.world.rotating.faults.clone();
    let fails = move || faults.at(0, support::restores::rotating::host::faults::Broken::Before);
    let asked = bench.give(
        &eva,
        ("POST", "/api/1/keys/recovery"),
        Some(json!({ "recovery": typed(&bench) })),
    );
    assert_eq!(asked.status, 403);
    *bench.world.happens.lock().expect("no panic") = Some(("describe", Box::new(fails)));
    let given = bench.confirm(&mut eva, "eva").expect("no task");
    assert_eq!(
        (&given["state"], &given["recovery_key"]),
        (&json!("refused"), &Value::Null)
    );
    assert!(
        bench.world.happens.lock().expect("no panic").is_none(),
        "its page was asked for"
    );
    assert!(!bench.world.rotating.helper_keys().has_waiting_recovery());
}

/// The backup of an uninstall fails: its page shows no step that is left.
#[test]
fn adm_8_1_an_uninstall_whose_backup_fails_has_no_last_step() {
    let bench = Bench::new("uninstall-fails");
    let mut eva = bench.enter("eva");
    let computer = &bench.world.rotating.computer;
    computer.computer().failing.insert("ornis-nucifraga-backup".into());
    let task = bench
        .give_confirmed((&mut eva, "eva"), ("POST", "/api/1/uninstall"), None)
        .expect_err("a task");
    let ended = bench.ended(&eva, &task);
    assert_eq!(
        (&ended["state"], &ended["kind"]),
        (&json!("failed"), &json!("uninstall"))
    );
    assert_eq!(ended.get("last_step").filter(|step| !step.is_null()), None, "{ended}");
}

#[test]
fn adm_7_1_one_order_at_a_time_and_the_other_hears_which_task_runs() {
    let bench = Bench::new("one-at-a-time");
    let mut eva = bench.enter("eva");
    let content = json!({ "recovery": typed(&bench), "with_root": false });
    let order = ("POST", "/api/1/keys/rotation");
    let asked = bench.give(&eva, order, Some(content));
    assert_eq!(asked.status, 403);
    let lock = ornis_durable::FileName::new("lock").expect("a name");
    let held = bench.behind.engine.disk.lock(&lock).expect("the disk").expect("free");
    for (method, path) in [("PUT", "/api/1/pause"), ("POST", "/api/1/backups")] {
        let refused = bench.give(&eva, (method, path), None);
        assert_eq!(
            (refused.status, &body(&refused)["code"]),
            (409, &json!("ORN_ADM_BUSY")),
            "{path}"
        );
    }
    let refused = bench.confirm(&mut eva, "eva").expect("no task");
    assert_eq!(refused["problem"]["code"], "ORN_ADM_BUSY");
    drop(held);
}

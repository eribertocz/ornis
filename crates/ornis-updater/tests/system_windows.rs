//! The real updater as a service of Windows (PRC-5.2, ARC-1.3, ARC-1.4): it installs an invented row in
//! this computer and removes it. `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::MemoryLog;
use ornis_local_call::{CallError, Caller, PipeCaller};
use ornis_module::Layout;
use ornis_updater::{COPIES, StagedRow, layout_here, platform_here, updater_here};
use ornis_windows::{own_sid, set_service_environment, start_service, stop_and_wait, view_service};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::staging::Staged;
use support::{ROW, TASK, TestVerifier, files, table, task, version};

const PIPE: &str = r"\\.\pipe\ornis-updater";
/// The account of the system.
const SYSTEM: &str = "S-1-5-18";

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "never: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn runs(service: &str) -> bool {
    view_service(service)
        .expect("asked")
        .is_some_and(|view| view.is_running)
}

/// The variable with the file where the service of the client writes its answer.
const ANSWER: &str = "ORNIS_TEST_ANSWER";
/// The variable with the message that it sends.
const MESSAGE: &str = "ORNIS_TEST_MESSAGE";

/// Call the updater as the account of this process, and write the answer: what the service of `ornis`
/// runs in the place of its program.
#[test]
#[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
fn call_as_this_account() {
    // Without the variables nobody started it: it is only the other half.
    let (Ok(file), Ok(message)) = (std::env::var(ANSWER), std::env::var(MESSAGE)) else {
        return;
    };
    let answer = PipeCaller::new(PIPE, SYSTEM).call(message.as_bytes());
    let text = answer.map_or_else(
        |error| format!("{error:?}"),
        |answer| String::from_utf8(answer).expect("text"),
    );
    let new = format!("{file}.new");
    std::fs::write(&new, text).expect("written");
    std::fs::rename(new, file).expect("renamed");
}

fn install(layout: &Layout) {
    let files = files();
    let staged = Staged::new("system", &files, &table(&files, |_| {}));
    let updater = updater_here(layout.clone(), Arc::new(MemoryLog::default())).expect("an office door");
    let source = StagedRow {
        given: staged.given(),
        copies: layout.updater().join(COPIES),
        version: version(ROW),
        platform: platform_here().expect("a platform"),
        verifier: &TestVerifier,
        trust: PathBuf::new(),
    };
    updater.install(task(), &source).expect("installed");
    // The program of the fixtures is invented bytes: the real one takes its place.
    let own = layout.current().join("ornis/ornis-updater.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_ornis-updater"), own).expect("copied");
}

/// The answer to `operation` when the service `name` asks, with its own account: the real one of
/// `ornis`, or that of a module.
fn call_as(layout: &Layout, name: &str, operation: &Value) -> String {
    let folder = if name == "ornis" {
        layout.data().join(r"state\ornis")
    } else {
        layout.data().join(r"logs\accipiter")
    };
    let answer = folder.join("answer");
    let _earlier = std::fs::remove_file(&answer);
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    let variables = [format!("{ANSWER}={}", answer.display()), format!("{MESSAGE}={request}")];
    set_service_environment(name, &variables).expect("the environment");
    // The service manager gives up on a program that is no service: by then it has called.
    let program = layout.current().join(r"ornis\client.exe");
    std::fs::copy(std::env::current_exe().expect("a program"), &program).expect("copied");
    let line = format!("\"{}\" --ignored --exact call_as_this_account", program.display());
    let status = Command::new("sc.exe")
        .args(["config", name, "binPath=", &line])
        .status()
        .expect("ran");
    assert!(status.success());
    let _it_is_no_service = start_service(name, &[]);
    until("the answer", || answer.exists());
    until("the client ends", || !runs(name));
    std::fs::read_to_string(answer).expect("text")
}

fn outcome(layout: &Layout, operation: &Value) -> Value {
    let answer = call_as(layout, "ornis", operation);
    let answer: Value = serde_json::from_str(&answer).unwrap_or_else(|_| json!({ "outcome": answer }));
    answer["outcome"].clone()
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_2_arc_1_3_and_arc_1_4_the_account_of_ornis_and_no_other_uses_the_updater() {
    let layout = layout_here().expect("folders");
    install(&layout);
    start_service("ornis-updater", &[]).expect("started");
    until("the updater runs", || runs("ornis-updater"));

    // An administrator, which is not the account of `ornis`, cannot even open the pipe; and one that
    // expects another receiver sends nothing.
    let own = PipeCaller::new(PIPE, SYSTEM).call(b"{}");
    assert!(own.is_err(), "{own:?}");
    assert_ne!(own_sid().expect("an account"), SYSTEM);
    let start = json!({ "kind": "service", "service": "ornis-accipiter", "action": "start" });
    let stranger = call_as(&layout, "ornis-accipiter", &start);
    assert!(
        stranger.starts_with("Failed") || stranger == format!("{:?}", CallError::Closed),
        "{stranger}"
    );

    // On Windows `ornis` itself starts its services.
    assert_eq!(outcome(&layout, &start), "refused");
    let secret = json!({ "kind": "client", "issuer": "bundled", "value": "of a client" });
    let write = json!({ "kind": "write-secret", "module": "accipiter", "secret": secret });
    assert_eq!(outcome(&layout, &write), "done");
    let written = layout
        .data()
        .join(r"secrets\accipiter\identity.issuers.bundled.client_secret");
    assert_eq!(
        std::fs::read(&written).expect("an administrator reads it"),
        b"of a client"
    );

    // Case 26: the power goes in the middle of an operation, and the next start ends it.
    stop_and_wait("ornis-updater", Duration::from_secs(30)).expect("stopped");
    let journal = json!({ "version": 1, "task": TASK, "operation": "uninstall", "from": ROW, "path": [],
                          "row": null, "step": "remove", "committed": true });
    std::fs::write(layout.updater().join("journal.json"), journal.to_string()).expect("written");
    start_service("ornis-updater", &[]).expect("started");
    until("everything but its own program is removed", || {
        let absent = |service: &str| view_service(service).is_ok_and(|view| view.is_none());
        let folders = ["state", "secrets", "logs", "configuration", "updater"].map(|name| layout.data().join(name));
        absent("ornis") && absent("ornis-accipiter") && folders.iter().all(|folder| !folder.exists())
    });
    // The program that ran leaves its place at once, and is deleted at the next start under another name:
    // what is installed again meanwhile stays.
    until("the updater ends", || !runs("ornis-updater"));
    assert!(!layout.programs_parent().exists());
    let manager = r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager";
    let pending = Command::new("reg")
        .args(["query", manager, "/v", "PendingFileRenameOperations"])
        .output()
        .expect("ran");
    let pending = String::from_utf8_lossy(&pending.stdout).into_owned();
    assert!(pending.contains(r"\Ornis.removed-"), "{pending}");
    assert!(!pending.contains(r"\Ornis\"), "{pending}");
}

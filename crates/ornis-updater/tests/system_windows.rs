//! The real updater as a service of Windows (PRC-5.2, ARC-1.3, ARC-1.4): it installs an invented row in
//! this computer and removes it. `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::MemoryLog;
use ornis_local_call::{CallError, PipeCaller};
use ornis_module::Layout;
use ornis_ports::SimulatedPorts;
use ornis_updater::{COPIES, SimulatedComputer, StagedRow, layout_here, platform_here, updater_here};
use ornis_windows::{
    is_elevated_administrator, own_sid, set_service_environment, start_service, stop_and_wait, view_service,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::staging::Staged;
use support::{ROW, TASK, TestVerifier, ask, files, table, task, version};

const PIPE: &str = r"\\.\pipe\ornis-updater";
/// The call of `ornis` to the issuing helper, and the account that answers it.
const HELPER: &str = r"\\.\pipe\ornis-issuing-helper-ornis";
const HELPER_ACCOUNT: &str = r"NT SERVICE\ornis-issuing-helper";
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
/// The variables with the call that it uses, and the account that answers it.
const CALL: &str = "ORNIS_TEST_CALL";
const RECEIVER: &str = "ORNIS_TEST_RECEIVER";

/// The beginning of a message that is for the service manager: stop this service.
const STOP: &str = "stop ";

/// Call the updater, or the service manager, as the account of this process, and write the answer: what the service of
/// `ornis` runs in the place of its program.
#[test]
#[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
fn call_as_this_account() {
    // Without the variables nobody started it: it is only the other half.
    let (Ok(file), Ok(message)) = (std::env::var(ANSWER), std::env::var(MESSAGE)) else {
        return;
    };
    let call = std::env::var(CALL).expect("a call");
    let receiver = std::env::var(RECEIVER).expect("an account");
    let text = if let Some(service) = message.strip_prefix(STOP) {
        let stopped = stop_and_wait(service, Duration::from_secs(20));
        stopped.map_or_else(|error| format!("{:?}", error.kind()), |_| "stopped".to_owned())
    } else {
        let answer = {
            let is_updater = call == PIPE;
            ask(&PipeCaller::new(call, receiver), is_updater, message.as_bytes())
        };
        answer.map_or_else(
            |error| format!("{error:?}"),
            |answer| String::from_utf8(answer).expect("text"),
        )
    };
    let new = format!("{file}.new");
    std::fs::write(&new, text).expect("written");
    std::fs::rename(new, file).expect("renamed");
}

fn install(layout: &Layout) {
    let files = files();
    let staged = Staged::new("system", &files, &table(&files, |_| {}));
    let mut updater = updater_here(layout.clone(), Arc::new(MemoryLog::default())).expect("an office door");
    // What the runner has, its free space and its programs on the ports, is not what is tried here.
    updater.computer = Arc::new(SimulatedComputer::default());
    updater.network.ports = Arc::new(SimulatedPorts::default());
    let source = StagedRow {
        given: staged.given(),
        copies: layout.updater().join(COPIES),
        version: version(ROW),
        platform: platform_here().expect("a platform"),
        verifier: &TestVerifier,
        trust: PathBuf::new(),
    };
    updater.install(task(), &source).expect("installed");
    // The programs of the fixtures are invented bytes: the real ones take their place.
    let own = Path::new(env!("CARGO_BIN_EXE_ornis-updater"));
    let programs = layout.current().join("ornis");
    std::fs::copy(own, programs.join("ornis-updater.exe")).expect("copied");
    for name in ["ornis-service-host.exe", "ornis-issuing-helper.exe"] {
        std::fs::copy(find_program(own, name), programs.join(name)).expect("copied");
    }
}

/// Another program of `ornis`, which cargo built with the tests of its own crate: the newest one below the folder
/// of cargo.
fn find_program(own: &Path, name: &str) -> PathBuf {
    let is_target = |folder: &&Path| folder.join("debug").is_dir();
    let mut folders = vec![own.ancestors().find(is_target).expect("the folder of cargo").to_owned()];
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, kind) = (entry.path(), entry.file_type().expect("a kind"));
            if kind.is_dir() {
                folders.push(path);
            } else if path.file_name().is_some_and(|file| file == name) {
                found.push(path);
            }
        }
    }
    let made = |path: &PathBuf| path.metadata().and_then(|file| file.modified()).expect("readable");
    found.into_iter().max_by_key(made).expect("the program is built")
}

/// The answer of the updater to `operation` when the service `name` asks, with its own account: the real one of
/// `ornis`, or that of a module.
fn call_as(layout: &Layout, name: &str, operation: &Value) -> String {
    call(layout, name, [PIPE, SYSTEM], operation)
}

/// The answer to `operation` of the other end of a call, given with its account.
fn call(layout: &Layout, name: &str, end: [&str; 2], operation: &Value) -> String {
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    said(layout, name, end, &request)
}

/// What comes of `message` when the account of the service `name` sends it.
fn said(layout: &Layout, name: &str, [pipe, receiver]: [&str; 2], message: &str) -> String {
    let folder = if name == "ornis" {
        layout.data().join(r"state\ornis")
    } else {
        layout.data().join(r"logs\accipiter")
    };
    let answer = folder.join("answer");
    let _earlier = std::fs::remove_file(&answer);
    let variables = [
        format!("{ANSWER}={}", answer.display()),
        format!("{MESSAGE}={message}"),
        format!("{CALL}={pipe}"),
        format!("{RECEIVER}={receiver}"),
    ];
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

/// The answer of the updater to this process, which is an elevated administrator.
fn told_here(operation: &Value) -> Value {
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    let answer = ask(&PipeCaller::new(PIPE, SYSTEM), true, request.as_bytes());
    serde_json::from_slice(&answer.expect("answered")).expect("JSON")
}

/// Case 9b of the console: `ornis` does not remove the installation, and an administrator of the computer does.
fn only_an_administrator_uninstalls(layout: &Layout) {
    let uninstall = json!({ "kind": "uninstall" });
    let answer = call_as(layout, "ornis", &uninstall);
    assert!(answer.contains("\"wrong-caller\""), "{answer}");
    assert!(layout.updater().join("installed.json").exists());
    assert!(view_service("ornis-accipiter").expect("asked").is_some());
    let answer = told_here(&uninstall);
    assert_eq!(answer["outcome"], "done", "{answer}");
    until("the updater ends", || {
        view_service("ornis-updater").is_ok_and(|view| view.is_none())
    });
    assert!(!layout.programs_parent().exists());
}

/// What the firewall, the names and the trust of this computer have of the installation `office`.
fn network() -> [bool; 3] {
    let rules = ornis_windows::firewall_rules().expect("read");
    let windows = ornis_windows::windows_folder().expect("a folder");
    let hosts = std::fs::read_to_string(windows.join(r"System32\drivers\etc\hosts")).expect("readable");
    let roots = ornis_windows::root_certificates().expect("read");
    let name = b"office root";
    [
        rules.keys().any(|rule| rule.starts_with("Ornis-")),
        hosts.contains("office-admin.local"),
        roots
            .iter()
            .any(|root| root.windows(name.len()).any(|part| part == name)),
    ]
}

/// The address that the real issuing helper and the real updater prepare for the account of `ornis`
/// (PRC-5.2 and PRC-5.3): the authority, the trust, the firewall and the names, and then a leaf.
fn the_address_is_prepared(layout: &Layout) {
    assert_eq!(network(), [false; 3]);
    start_service("ornis-issuing-helper", &[]).expect("started");
    until("the helper runs", || runs("ornis-issuing-helper"));
    let account = ornis_windows::sid_of_account(HELPER_ACCOUNT).expect("an account");
    let of_helper = [HELPER, account.as_str()];
    let create = json!({ "kind": "create", "installation": "office" });
    let stranger = call(layout, "ornis-accipiter", of_helper, &create);
    assert!(serde_json::from_str::<Value>(&stranger).is_err(), "{stranger}");
    let made = call(layout, "ornis", of_helper, &create);
    let made: Value = serde_json::from_str(&made).unwrap_or_else(|_| json!({ "outcome": made }));
    assert_eq!(made["outcome"], "done", "{made}");
    let ports = json!([80, 443, 5353, 7443, 8443, 9443, 10443]);
    let prepare = json!({ "kind": "prepare-address", "installation": "office", "root": made["authority"]["root"],
                          "ranges": ["10.0.0.0/8"], "ports": ports, "exposed": false, "address": null });
    for _ in 0..2 {
        let prepared = call_as(layout, "ornis", &prepare);
        assert!(prepared.contains("\"done\""), "{prepared}");
        assert_eq!(network(), [true; 3]);
    }
    let secret = json!({ "kind": "leaf", "again": false });
    let leaf = json!({ "kind": "write-secret", "module": "accipiter", "secret": secret });
    let answer = call_as(layout, "ornis", &leaf);
    assert!(answer.contains("\"done\"") && answer.contains("\"until\""), "{answer}");
}

/// Case 40: neither the updater nor the system lets `ornis` stop who signs the leaves, as it lets it stop a module.
fn the_issuing_helper_is_not_of_ornis(layout: &Layout) {
    for action in ["stop", "restart", "start"] {
        let act = json!({ "kind": "service", "service": "ornis-issuing-helper", "action": action });
        assert_eq!(outcome(layout, &act), "refused", "{action}");
    }
    let stop = |service: &str| said(layout, "ornis", [PIPE, SYSTEM], &format!("{STOP}{service}"));
    assert_eq!(stop("ornis-issuing-helper"), "PermissionDenied");
    assert_eq!(stop("ornis-accipiter"), "stopped");
    assert!(runs("ornis-issuing-helper"));
    let secret = json!({ "kind": "leaf", "again": true });
    let leaf = json!({ "kind": "write-secret", "module": "accipiter", "secret": secret });
    let answer = call_as(layout, "ornis", &leaf);
    assert!(
        answer.contains("\"done\"") && answer.contains("\"is_new\":true"),
        "{answer}"
    );
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_2_arc_1_3_and_arc_1_4_the_account_of_ornis_and_no_other_uses_the_updater() {
    let layout = layout_here().expect("folders");
    install(&layout);
    start_service("ornis-updater", &[]).expect("started");
    until("the updater runs", || runs("ornis-updater"));

    // An elevated administrator is heard, and told that this operation is not its own.
    assert!(is_elevated_administrator());
    assert_ne!(own_sid().expect("an account"), SYSTEM);
    let start = json!({ "kind": "service", "service": "ornis-accipiter", "action": "start" });
    assert_eq!(told_here(&start)["reason"], "wrong-caller");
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

    the_address_is_prepared(&layout);
    the_issuing_helper_is_not_of_ornis(&layout);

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
    // It does all of it while it is still starting, so that it does not "run" yet: its end is that its service goes.
    until("the updater ends", || {
        view_service("ornis-updater").is_ok_and(|view| view.is_none())
    });
    assert!(!layout.programs_parent().exists());
    assert_eq!(network(), [false; 3], "as before");
    let manager = r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager";
    let pending = Command::new("reg")
        .args(["query", manager, "/v", "PendingFileRenameOperations"])
        .output()
        .expect("ran");
    let pending = String::from_utf8_lossy(&pending.stdout).into_owned();
    assert!(pending.contains(r"\Ornis.removed-"), "{pending}");
    assert!(!pending.contains(r"\Ornis\"), "{pending}");

    // Installed again, and removed by its operation 5.
    install(&layout);
    start_service("ornis-updater", &[]).expect("started");
    until("the updater runs", || runs("ornis-updater"));
    only_an_administrator_uninstalls(&layout);
}

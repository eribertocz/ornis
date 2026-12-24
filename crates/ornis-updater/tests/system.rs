//! The real updater under the real systemd, called by the real account of `ornis` (ARC-1.3, PRC-5.2):
//! it installs an invented row in this computer and removes it. `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::MemoryLog;
use ornis_local_call::{Caller, SocketCaller};
use ornis_module::Layout;
use ornis_updater::{COPIES, StagedRow, Updater, layout_here, platform_here, updater_here};
use serde_json::{Value, json};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::staging::Staged;
use support::{ROW, TASK, TestVerifier, files, table, task, version};

/// What the client program reads: the message that it sends.
const MESSAGE: &str = "ORNIS_TEST_MESSAGE";
/// Where the test puts itself, so that every account can run it.
const CLIENT: &str = "/srv/ornis-test-client";
/// The invented service: it is ready at once, and stops when it is asked to.
const SERVICE: &str = "#!/bin/sh\n[ \"$1\" = serve ] || exit 0\ntrap 'exit 0' TERM\necho '{\"message\":\"up\"}'\nwhile :; do sleep 0.05; done\n";

fn run(program: &str, arguments: &[&str]) -> Output {
    Command::new(program).args(arguments).output().expect("ran")
}

fn systemctl(arguments: &[&str]) -> bool {
    run("systemctl", arguments).status.success()
}

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Call the updater as the account of this process, and write its answer: what [`call_as`] starts.
#[test]
#[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
fn call_as_this_account() {
    // Without the variable nobody started it: it is only the other half.
    let Ok(message) = std::env::var(MESSAGE) else {
        return;
    };
    let answer = SocketCaller::new("/run/ornis-updater/call", 0).call(message.as_bytes());
    let answer = answer.map(|answer| String::from_utf8(answer).expect("text"));
    let mut output = std::io::stdout();
    std::io::Write::write_all(&mut output, format!("\nANSWER {answer:?}\n").as_bytes()).expect("written");
}

/// A command of the account `name`, with its own group only.
fn as_account(name: &str) -> Command {
    let mut command = Command::new("setpriv");
    command.args([
        format!("--reuid={name}"),
        format!("--regid={name}"),
        "--clear-groups".into(),
    ]);
    command.current_dir("/");
    command
}

/// The answer to `operation` when the account `name` asks, or `None` when it is not even heard.
fn call_as(name: &str, operation: &Value) -> Option<Value> {
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    let mut command = as_account(name);
    command
        .arg(CLIENT)
        .args(["--ignored", "--exact", "--nocapture", "call_as_this_account"]);
    let output = command.env(MESSAGE, request).output().expect("ran");
    let text = String::from_utf8(output.stdout).expect("text");
    let answer = text
        .lines()
        .find_map(|line| line.strip_prefix("ANSWER "))
        .expect("an answer");
    let answer = answer.strip_prefix("Ok(")?.strip_suffix(')')?;
    let answer: String = serde_json::from_str(answer).expect("a text");
    Some(serde_json::from_str(&answer).expect("JSON"))
}

fn outcome(operation: &Value) -> Value {
    call_as("ornis", operation).expect("answered")["outcome"].clone()
}

fn can_read(name: &str, path: &Path) -> bool {
    as_account(name)
        .arg("cat")
        .arg(path)
        .output()
        .expect("ran")
        .status
        .success()
}

/// The updater of this computer and the staged files of the invented row.
fn updater() -> (Updater, Staged) {
    let files = files();
    let staged = Staged::new("system", &files, &table(&files, |_| {}));
    let layout = layout_here().expect("folders");
    let updater = updater_here(layout, Arc::new(MemoryLog::default())).expect("an office door");
    (updater, staged)
}

fn install(layout: &Layout) {
    let (updater, staged) = updater();
    let source = StagedRow {
        given: staged.given(),
        copies: layout.updater().join(COPIES),
        version: version(ROW),
        platform: platform_here().expect("a platform"),
        verifier: &TestVerifier,
        trust: PathBuf::new(),
    };
    updater.install(task(), &source).expect("installed");
    // The programs of the fixtures are invented bytes: the real ones, and a script, take their place.
    let current = layout.current();
    let own = Path::new(env!("CARGO_BIN_EXE_ornis-updater"));
    for name in ["ornis-updater", "ornis-service-host", "ornis"] {
        let from = if name == "ornis-updater" {
            own.to_owned()
        } else {
            find_program(own, name)
        };
        std::fs::copy(from, current.join("ornis").join(name)).expect("copied");
    }
    std::fs::write("/etc/ornis/ornis/ornis.toml", "").expect("written");
    std::fs::set_permissions("/etc/ornis/ornis/ornis.toml", PermissionsExt::from_mode(0o644)).expect("a mode");
    for script in ["accipiter/accipiter", "menura/menura"] {
        std::fs::write(current.join(script), SERVICE).expect("written");
    }
    std::fs::copy(std::env::current_exe().expect("a program"), CLIENT).expect("copied");
    std::fs::set_permissions(CLIENT, PermissionsExt::from_mode(0o755)).expect("a mode");
}

/// Another program of `ornis`, which cargo built with the tests of its own crate: the newest one, wherever
/// this version puts it.
fn find_program(own: &Path, name: &str) -> PathBuf {
    let target = own
        .ancestors()
        .find(|folder| folder.join("debug").is_dir())
        .expect("the folder of cargo");
    let arguments = ["-name", name, "-type", "f", "-perm", "/111"];
    let found = Command::new("find").arg(target).args(arguments).output().expect("ran");
    let found = String::from_utf8(found.stdout).expect("text");
    let made = |path: &PathBuf| path.metadata().and_then(|file| file.modified()).expect("readable");
    found
        .lines()
        .map(PathBuf::from)
        .max_by_key(made)
        .expect("the program is built")
}

fn has_nothing_of_ornis() -> bool {
    let folders = [
        "/opt/ornis",
        "/etc/ornis",
        "/var/lib/ornis",
        "/var/log/ornis",
        "/etc/sysusers.d/ornis.conf",
    ];
    let names = |path: &str| std::fs::read_to_string(path).expect("readable").contains("ornis");
    let units = std::fs::read_dir("/etc/systemd/system").expect("readable");
    let units = units
        .flatten()
        .any(|unit| unit.file_name().to_string_lossy().starts_with("ornis"));
    folders.iter().all(|path| !Path::new(path).exists()) && !names("/etc/passwd") && !names("/etc/group") && !units
}

/// The process of the service `name`.
fn process(name: &str) -> String {
    let shown = run("systemctl", &["show", "--property=MainPID", "--value", name]);
    String::from_utf8(shown.stdout).expect("text").trim().to_owned()
}

/// Case 1 of PRC-1.3: the real `ornis` starts in its unit, and when it dies the services go on and the
/// service manager starts it again.
fn ornis_is_killed_and_comes_back() {
    let started = || {
        let logs = std::fs::read_dir("/var/log/ornis/ornis").expect("readable").flatten();
        let logs = logs.filter_map(|file| std::fs::read_to_string(file.path()).ok());
        logs.map(|log| log.matches("ornis started").count()).sum::<usize>()
    };
    assert!(systemctl(&["start", "ornis"]));
    until("ornis starts", || started() == 1);
    let (ornis, service) = (process("ornis"), process("ornis-accipiter"));
    assert!(systemctl(&["kill", "--signal=KILL", "ornis"]));
    until("ornis starts again", || started() == 2);
    assert_ne!(process("ornis"), ornis);
    assert_eq!(process("ornis-accipiter"), service);
    assert!(systemctl(&["is-active", "ornis-accipiter"]));
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_1_3_case_1_prc_5_2_and_arc_1_3_the_account_of_ornis_and_no_other_uses_the_updater() {
    let layout = layout_here().expect("folders");
    assert!(has_nothing_of_ornis(), "a computer without ornis");
    install(&layout);
    assert!(systemctl(&["start", "ornis-updater"]));
    until("the socket", || Path::new("/run/ornis-updater/call").exists());
    let folder = std::fs::metadata("/run/ornis-updater").expect("readable");
    assert_eq!((folder.uid(), folder.mode() & 0o777), (0, 0o755));

    // Case 1: the account of a module, and that of nobody, are not even heard.
    let start = json!({ "kind": "service", "service": "ornis-accipiter", "action": "start" });
    for stranger in ["ornis-accipiter", "nobody"] {
        let name = if stranger == "nobody" { "65534" } else { stranger };
        assert_eq!(call_as(name, &start), None, "{stranger}");
    }
    assert_eq!(outcome(&start), "done");
    until("the service", || systemctl(&["is-active", "ornis-accipiter"]));

    // Case 22b: nothing else is started, neither by the updater nor by systemd itself.
    for wrong in ["ornis-updater", "ornis-x", "systemd-journald"] {
        let wrong = json!({ "kind": "service", "service": wrong, "action": "restart" });
        assert_eq!(outcome(&wrong), "refused", "{wrong}");
    }
    for arguments in [
        &["systemctl", "--no-ask-password", "stop", "ornis-accipiter"][..],
        &["systemctl", "--no-ask-password", "start", "ornis-accipiter-version"],
        &["systemd-run", "--no-ask-password", "--unit=ornis-x", "true"],
    ] {
        let status = as_account("ornis").args(arguments).output().expect("ran").status;
        assert!(!status.success(), "{arguments:?}");
    }
    assert!(systemctl(&["is-active", "ornis-accipiter"]));

    // Case 9: each account reads its own secrets and no other; `ornis` reads none that it sent.
    let secret = json!({ "kind": "client", "issuer": "bundled", "value": "of a client" });
    assert_eq!(
        outcome(&json!({ "kind": "write-secret", "module": "accipiter", "secret": secret })),
        "done"
    );
    let mut secrets = 0;
    for file in std::fs::read_dir(layout.data().join("secrets/accipiter")).expect("readable") {
        let path = file.expect("a file").path();
        secrets += 1;
        assert_eq!(path.metadata().expect("readable").mode() & 0o777, 0o400);
        for (name, reads) in [
            ("ornis-accipiter", true),
            ("ornis-menura", false),
            ("ornis", false),
            ("65534", false),
        ] {
            assert_eq!(can_read(name, &path), reads, "{name} {}", path.display());
        }
    }
    assert_eq!(secrets, 2);
    ornis_is_killed_and_comes_back();
    // Without a firewall, nothing is opened for `ornis` only.
    assert_eq!(
        outcome(&json!({ "kind": "open-for-ornis", "services": ["accipiter"] })),
        "refused"
    );

    // Case 26: the power goes in the middle of an operation, and the next start ends it. The journal
    // of the uninstallation is what its first step leaves.
    let journal = json!({ "version": 1, "task": TASK, "operation": "uninstall", "from": ROW, "path": [],
                          "row": null, "step": "remove", "committed": true });
    assert!(systemctl(&["kill", "--signal=KILL", "ornis-updater"]));
    std::fs::write(layout.updater().join("journal.json"), journal.to_string()).expect("written");
    until("everything is removed", has_nothing_of_ornis);

    // Installed again, and removed by its operation 5.
    install(&layout);
    assert!(systemctl(&["start", "ornis-updater", "ornis-accipiter"]));
    until("the socket", || Path::new("/run/ornis-updater/call").exists());
    assert_eq!(outcome(&json!({ "kind": "uninstall" })), "done");
    until("everything is removed", has_nothing_of_ornis);
    std::fs::remove_file(CLIENT).expect("removed");
}

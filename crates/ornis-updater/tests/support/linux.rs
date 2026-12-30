//! A real computer of Linux, with its accounts and its systemd, as the tests of `just system` use it.
#![cfg(target_os = "linux")]

use super::staging::Staged;
use super::{ROW, TASK, TestVerifier, ask, table, task, uninstallation, version};
use ornis_durable::MemoryLog;
use ornis_local_call::SocketCaller;
use ornis_module::Layout;
use ornis_ports::SimulatedPorts;
use ornis_test_fixtures::ReleaseFiles;
use ornis_updater::{COPIES, SimulatedComputer, StagedRow, platform_here, updater_here};
use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the client program reads: the message that it sends.
const MESSAGE: &str = "ORNIS_TEST_MESSAGE";
/// The variables with the call that it uses, and the account that receives it.
const SOCKET: &str = "ORNIS_TEST_SOCKET";
const RECEIVER: &str = "ORNIS_TEST_RECEIVER";
/// The call of `ornis` to the updater, and to the issuing helper.
pub const UPDATER: &str = "/run/ornis-updater/call";
pub const HELPER: &str = "/run/ornis-issuing-helper/ornis";
/// Where the test puts itself, so that every account can run it.
pub const CLIENT: &str = "/srv/ornis-test-client";
pub fn run(program: &str, arguments: &[&str]) -> Output {
    Command::new(program).args(arguments).output().expect("ran")
}

pub fn systemctl(arguments: &[&str]) -> bool {
    run("systemctl", arguments).status.success()
}

pub fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Call the updater as the account of this process, and write its answer: what [`call_as`] starts.
pub fn call_as_this_account() {
    // Without the variable nobody started it: it is only the other half.
    let Ok(message) = std::env::var(MESSAGE) else {
        return;
    };
    let socket = std::env::var(SOCKET).expect("a call");
    let receiver = std::env::var(RECEIVER).expect("an account").parse().expect("a number");
    let is_updater = socket == UPDATER;
    let answer = ask(&SocketCaller::new(socket, receiver), is_updater, message.as_bytes());
    let answer = answer.map(|answer| String::from_utf8(answer).expect("text"));
    let mut output = std::io::stdout();
    output
        .write_all(format!("\nANSWER {answer:?}\n").as_bytes())
        .expect("written");
}

/// A command of the account `name`, with its own group only; that of `ornis`, also with the group that its unit
/// gives it to reach the issuing helper.
pub fn as_account(name: &str) -> Command {
    let mut command = Command::new("setpriv");
    let groups = if name == "ornis" {
        "--groups=ornis-issuing-helper"
    } else {
        "--clear-groups"
    };
    command.args([format!("--reuid={name}"), format!("--regid={name}"), groups.into()]);
    command.current_dir("/");
    command
}

/// The answer of the updater to `operation` when the account `name` asks, or `None` when it is not even heard.
pub fn call_as(name: &str, operation: &Value) -> Option<Value> {
    call(name, UPDATER, 0, operation)
}

/// The answer to `operation` of what listens on `socket` as the account `receiver`.
pub fn call(name: &str, socket: &str, receiver: u32, operation: &Value) -> Option<Value> {
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    let mut command = as_account(name);
    command
        .arg(CLIENT)
        .args(["--ignored", "--exact", "--nocapture", "call_as_this_account"]);
    command.env(SOCKET, socket).env(RECEIVER, receiver.to_string());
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

pub fn outcome(operation: &Value) -> Value {
    call_as("ornis", operation).expect("answered")["outcome"].clone()
}

pub fn can_read(name: &str, path: &Path) -> bool {
    as_account(name)
        .arg("cat")
        .arg(path)
        .output()
        .expect("ran")
        .status
        .success()
}

/// Another program of `ornis`, which cargo built with the tests of its own crate: the newest one, wherever
/// this version puts it.
pub fn find_program(own: &Path, name: &str) -> PathBuf {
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

pub fn has_nothing_of_ornis() -> bool {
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
pub fn process(name: &str) -> String {
    let shown = run("systemctl", &["show", "--property=MainPID", "--value", name]);
    String::from_utf8(shown.stdout).expect("text").trim().to_owned()
}

/// An installation of a test, which goes from this computer when it drops, also when the test failed: the next one needs a
/// computer without it.
#[must_use]
pub struct Installed(Layout);

impl Drop for Installed {
    fn drop(&mut self) {
        let is_there = || self.0.programs_parent().exists();
        if !is_there() {
            return;
        }
        // Whatever fails here says nothing: the failure of the test does.
        let _started = Command::new("systemctl").args(["start", "ornis-updater"]).status();
        let began = Instant::now();
        while is_there() && began.elapsed() < Duration::from_secs(60) {
            let _asked = ask(&SocketCaller::new(UPDATER, 0), true, uninstallation().as_bytes());
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// Install the invented row of `files` in this computer with the real updater, the real `programs` of `ornis` in the place of the
/// invented ones, and the client that every account can run.
pub fn install_row(layout: &Layout, files: &[ReleaseFiles], programs: &[&str]) -> Installed {
    let installed = Installed(layout.clone());
    let staged = Staged::new("system", files, &table(files, |_| {}));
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
    let own = Path::new(env!("CARGO_BIN_EXE_ornis-updater"));
    for name in programs {
        let from = if *name == "ornis-updater" {
            own.to_owned()
        } else {
            find_program(own, name)
        };
        let to = layout.current().join("ornis").join(name);
        std::fs::copy(from, &to).expect("copied");
        std::fs::set_permissions(to, PermissionsExt::from_mode(0o755)).expect("a mode");
    }
    std::fs::write("/etc/ornis/ornis/ornis.toml", "").expect("written");
    std::fs::set_permissions("/etc/ornis/ornis/ornis.toml", PermissionsExt::from_mode(0o644)).expect("a mode");
    std::fs::copy(std::env::current_exe().expect("a program"), CLIENT).expect("copied");
    std::fs::set_permissions(CLIENT, PermissionsExt::from_mode(0o755)).expect("a mode");
    installed
}

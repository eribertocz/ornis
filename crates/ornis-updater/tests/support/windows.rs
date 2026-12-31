//! A real computer of Windows, with its accounts and its Service Control Manager, as the tests with the rights of an administrator
//! use it.
#![cfg(windows)]

use super::staging::Staged;
use super::{ROW, TASK, TestVerifier, ask, table, task, uninstallation, version};
use ornis_durable::MemoryLog;
use ornis_local_call::PipeCaller;
use ornis_module::Layout;
use ornis_ports::SimulatedPorts;
use ornis_test_fixtures::ReleaseFiles;
use ornis_updater::{COPIES, SimulatedComputer, StagedRow, platform_here, updater_here};
use ornis_windows::{set_service_environment, start_service, stop_and_wait, view_service};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PIPE: &str = r"\\.\pipe\ornis-updater";
/// The call of `ornis` to the issuing helper, and the account that answers it.
pub const HELPER: &str = r"\\.\pipe\ornis-issuing-helper-ornis";
pub const HELPER_ACCOUNT: &str = r"NT SERVICE\ornis-issuing-helper";
/// The account of the system.
pub const SYSTEM: &str = "S-1-5-18";

pub fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "never: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn runs(service: &str) -> bool {
    view_service(service)
        .expect("asked")
        .is_some_and(|view| view.is_running)
}

/// The variable with the file where the service of the client writes its answer.
pub const ANSWER: &str = "ORNIS_TEST_ANSWER";
/// The variable with the message that it sends.
pub const MESSAGE: &str = "ORNIS_TEST_MESSAGE";
/// The variables with the call that it uses, and the account that answers it.
pub const CALL: &str = "ORNIS_TEST_CALL";
pub const RECEIVER: &str = "ORNIS_TEST_RECEIVER";

/// The beginning of a message that is for the service manager: stop this service.
pub const STOP: &str = "stop ";

/// The same, for one that reads this file.
pub const READ: &str = "read ";
/// The same, for one that writes this file.
pub const WRITE: &str = "write ";

/// Call the updater, or the service manager, as the account of this process, and write the answer: what the service of
/// `ornis` runs in the place of its program.
pub fn call_as_this_account() {
    // Without the variables nobody started it: it is only the other half.
    let (Ok(file), Ok(message)) = (std::env::var(ANSWER), std::env::var(MESSAGE)) else {
        return;
    };
    let call = std::env::var(CALL).expect("a call");
    let receiver = std::env::var(RECEIVER).expect("an account");
    let done = |done: std::io::Result<()>, what: &str| {
        done.map_or_else(|error| format!("{:?}", error.kind()), |()| what.to_owned())
    };
    let text = if let Some(service) = message.strip_prefix(STOP) {
        done(stop_and_wait(service, Duration::from_secs(20)), "stopped")
    } else if let Some(file) = message.strip_prefix(READ) {
        done(std::fs::read(file).map(drop), "read")
    } else if let Some(file) = message.strip_prefix(WRITE) {
        done(std::fs::write(file, "x"), "written")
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

/// An installation of a test, which goes from this computer when it drops, also when the test failed: the next one needs a
/// computer without it.
#[must_use]
pub struct Installed(Layout);

impl Drop for Installed {
    fn drop(&mut self) {
        let is_there = || {
            let has_updater = view_service("ornis-updater").is_ok_and(|view| view.is_some());
            has_updater || self.0.programs_parent().exists()
        };
        let began = Instant::now();
        while is_there() && began.elapsed() < Duration::from_secs(60) {
            // Whatever fails here says nothing: the failure of the test does.
            let _started = start_service("ornis-updater", &[]);
            let _asked = ask(&PipeCaller::new(PIPE, SYSTEM), true, uninstallation().as_bytes());
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// Install the invented row of `files` in this computer with the real updater, with the real `programs` of `ornis` in the place of
/// the invented ones.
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
        let to = layout.current().join("ornis").join(name);
        std::fs::copy(find_program(own, name), to).expect("copied");
    }
    installed
}

/// Another program of `ornis`, which cargo built with the tests of its own crate: the newest one below the folder
/// of cargo.
pub fn find_program(own: &Path, name: &str) -> PathBuf {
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
pub fn call_as(layout: &Layout, name: &str, operation: &Value) -> String {
    call(layout, name, [PIPE, SYSTEM], operation)
}

/// The answer to `operation` of the other end of a call, given with its account.
pub fn call(layout: &Layout, name: &str, end: [&str; 2], operation: &Value) -> String {
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    said(layout, name, end, &request)
}

/// What comes of `message` when the account of the service `name` sends it.
pub fn said(layout: &Layout, name: &str, [pipe, receiver]: [&str; 2], message: &str) -> String {
    let folder = match name {
        "ornis" => layout.data().join(r"state\ornis"),
        "ornis-accipiter" => layout.data().join(r"logs\accipiter"),
        // Its account writes nowhere.
        _ => for_everybody(),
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

pub fn outcome(layout: &Layout, operation: &Value) -> Value {
    let answer = call_as(layout, "ornis", operation);
    let answer: Value = serde_json::from_str(&answer).unwrap_or_else(|_| json!({ "outcome": answer }));
    answer["outcome"].clone()
}

/// The answer of the updater to this process, which is an elevated administrator.
pub fn told_here(operation: &Value) -> Value {
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    let answer = ask(&PipeCaller::new(PIPE, SYSTEM), true, request.as_bytes());
    serde_json::from_slice(&answer.expect("answered")).expect("JSON")
}

/// What the account of the service `name` gets when it reads `file`.
pub fn read_as(layout: &Layout, name: &str, file: &Path) -> String {
    said(layout, name, [PIPE, SYSTEM], &format!("{READ}{}", file.display()))
}

/// What it gets when it writes `file`.
pub fn write_as(layout: &Layout, name: &str, file: &Path) -> String {
    said(layout, name, [PIPE, SYSTEM], &format!("{WRITE}{}", file.display()))
}

/// A folder outside of the installation where every account writes.
pub fn for_everybody() -> PathBuf {
    let folder = ornis_windows::data_folder()
        .expect("a folder")
        .join("ornis-test-answers");
    std::fs::create_dir_all(&folder).expect("a folder");
    let status = Command::new("icacls.exe")
        .arg(&folder)
        .args(["/grant", "*S-1-1-0:(OI)(CI)F"])
        .stdout(std::process::Stdio::null())
        .status();
    assert!(status.expect("ran").success());
    folder
}

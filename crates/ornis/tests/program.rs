//! The real program `ornis`, as another process: its exit codes, its stop signal and what it
//! writes (PRC-7.5, DLV-7.2, DLV-7.4, ENG-1.15).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis::arguments::Folders;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Output, Stdio};
use support::folders;

fn ornis() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ornis"));
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }
    command
}

fn run(folders: &Folders) -> Command {
    let mut command = ornis();
    command.arg("run").arg("--configuration").arg(&folders.configuration);
    command.arg("--state").arg(&folders.state);
    command
}

/// Send the stop signal of DLV-7.2 to `process`, as a service manager does.
fn stop(process: &Child) {
    let process = process.id();
    let sent = if cfg!(windows) {
        // The group of the process is its own; the script joins its console to send the event.
        let script = format!(
            "$k = Add-Type -PassThru -Name K -Namespace W -MemberDefinition '\
             [DllImport(\"kernel32.dll\", SetLastError=true)] public static extern bool FreeConsole();\
             [DllImport(\"kernel32.dll\", SetLastError=true)] public static extern bool AttachConsole(uint p);\
             [DllImport(\"kernel32.dll\", SetLastError=true)] public static extern bool GenerateConsoleCtrlEvent(uint e, uint g);';\
             [void]$k::FreeConsole(); if (-not $k::AttachConsole({process})) {{ exit 3 }};\
             if (-not $k::GenerateConsoleCtrlEvent(1, {process})) {{ exit 4 }}"
        );
        Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .status()
    } else {
        Command::new("kill").args(["-TERM", &process.to_string()]).status()
    };
    assert!(sent.expect("the signal is sent").success());
}

/// The program once it said that it started, the rest of its output, and that first part.
fn started(folders: &Folders) -> (Child, BufReader<ChildStdout>, String) {
    let mut process = run(folders).spawn().expect("the program starts");
    let mut lines = BufReader::new(process.stdout.take().expect("its output"));
    let mut output = String::new();
    while !output.contains("ornis started") {
        assert!(lines.read_line(&mut output).expect("text") > 0, "it ended: {output}");
    }
    (process, lines, output)
}

/// Start the program and stop it: its exit code, its standard output and its standard error.
fn started_and_stopped(folders: &Folders) -> (Option<i32>, String, String) {
    let (mut process, mut lines, mut output) = started(folders);
    stop(&process);
    lines.read_to_string(&mut output).expect("text");
    let mut errors = String::new();
    let mut stream = process.stderr.take().expect("its errors");
    stream.read_to_string(&mut errors).expect("text");
    (process.wait().expect("it ends").code(), output, errors)
}

#[test]
fn prc_7_6_case_7f_one_at_a_time_and_a_killed_one_leaves_its_place() {
    let folders = folders("one", Some(""));
    let (mut first, _lines, _) = started(&folders);
    let (code, output, _) = texts(&run(&folders).output().expect("it runs"));
    assert_eq!(code, Some(1));
    assert!(output.contains("[ORN_PRC_ALREADY_RUNNING]"), "{output}");
    first.kill().expect("killed");
    first.wait().expect("ended");
    assert_eq!(started_and_stopped(&folders).0, Some(0));
}

fn texts(output: &Output) -> (Option<i32>, String, String) {
    let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).expect("text");
    (output.status.code(), text(&output.stdout), text(&output.stderr))
}

/// Every line is a log line of DLV-7.4.
fn check_log(output: &str) {
    for line in output.lines() {
        let line: serde_json::Value = serde_json::from_str(line).expect("a JSON object");
        for field in ["timestamp", "level", "message"] {
            assert!(line[field].is_string(), "{line}");
        }
    }
}

#[test]
fn prc_7_5_case_7e_exit_2_without_its_folders() {
    for arguments in [&[][..], &["run"], &["run", "--state", "x"], &["other"]] {
        let output = ornis().args(arguments).output().expect("it runs");
        let usage =
            "ornis run --configuration <folder> --state <folder>\nornis --version\nornis allow-new-recovery-key\n";
        assert_eq!(texts(&output), (Some(2), String::new(), usage.to_owned()));
    }
    let output = ornis().arg("--version").output().expect("it runs");
    let version = format!("ornis {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(texts(&output), (Some(0), version, String::new()));
}

#[test]
fn prc_7_5_case_7e_exit_1_with_an_invalid_configuration() {
    for (test, configuration) in [("exit-1-missing", None), ("exit-1-invalid", Some("x = 1"))] {
        let output = run(&folders(test, configuration)).output().expect("it runs");
        let (code, output, errors) = texts(&output);
        // Standard error is no terminal here: the error is only the log line.
        assert_eq!((code, errors.as_str()), (Some(1), ""));
        assert_eq!(output.lines().count(), 1);
        assert!(output.contains("[ORN_CFG_INVALID]"), "{output}");
        check_log(&output);
    }
}

#[test]
fn prc_7_5_case_7e_exit_0_when_the_system_stops_it() {
    let folders = folders("exit-0", Some("language = 'es'"));
    for _ in 0..2 {
        let (code, output, errors) = started_and_stopped(&folders);
        assert_eq!((code, errors.as_str()), (Some(0), ""), "{output}");
        assert!(output.contains("ornis stopped"), "{output}");
        check_log(&output);
    }
}

/// Every file under `folder`, with its content.
fn files(folder: &Path) -> Vec<(String, String)> {
    let entries = std::fs::read_dir(folder).expect("readable");
    let paths = entries.map(|entry| entry.expect("an entry").path());
    paths
        .map(|path| {
            let content = std::fs::read(&path).expect("readable");
            (
                path.display().to_string(),
                String::from_utf8_lossy(&content).into_owned(),
            )
        })
        .collect()
}

#[test]
fn eng_1_15_case_7_no_secret_is_in_any_output_log_or_file() {
    let hidden = "hidden-value-1";
    let wrong = format!(
        "backup.recovery_key = '{hidden}'\nnetwork.proxy = 'https://user:{hidden}@proxy.example.com'\n\
         mail.server = 'user:{hidden}@mail.example.com'\nidentity.issuer = 'https://id.example.com/?token={hidden}'\n"
    );
    for (test, configuration) in [("hidden-1", wrong), ("hidden-2", format!("x = '{hidden}"))] {
        let folders = folders(test, Some(&configuration));
        let (code, output, errors) = texts(&run(&folders).output().expect("it runs"));
        assert_eq!(code, Some(1));
        assert!(!output.contains(hidden) && !errors.contains(hidden), "{output}{errors}");
        assert_eq!(files(&folders.state), []);
    }
    let folders = folders("hidden-3", Some("roles.auditor.group = 'hidden-value-1'"));
    let (code, output, errors) = started_and_stopped(&folders);
    assert_eq!(code, Some(0));
    assert!(!output.contains(hidden) && !errors.contains(hidden));
    for (path, content) in files(&folders.state) {
        assert!(!content.contains(hidden), "{path}");
    }
}

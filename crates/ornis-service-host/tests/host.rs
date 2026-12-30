//! The service host with invented modules: what passes through it, what it keeps and what it never
//! waits for (PRC-2.1, PRC-7.3, PRC-8.6).
#![cfg(unix)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::FixedClock;
use ornis_durable::{Fault, SimulatedDisk};
use ornis_module::Hosted;
use ornis_service_host::kept::ServiceLog;
use ornis_service_host::ready::{LONGEST_WAIT, until_started};
use ornis_service_host::starting::may_start_now;
use serde_json::{Value, json};
use std::io::Cursor;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const EXAMPLE: &str = include_str!("../../ornis-module/contract/examples/service-1.json");
const HOST: &str = env!("CARGO_BIN_EXE_ornis-service-host");

/// A folder with the files of one invented service, whose program is `/bin/sh`.
struct World(PathBuf);

impl World {
    fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("ornis-host-{}-{test}", std::process::id()));
        std::fs::create_dir_all(folder.join("logs")).expect("a folder");
        let world = Self(folder);
        world.describe("exit 0", |_| {});
        world
    }

    /// Let the module be the script `script`, and change the rest with `change`.
    fn describe(&self, script: &str, change: impl FnOnce(&mut Value)) {
        let mut service: Value = serde_json::from_str(EXAMPLE).expect("JSON");
        service["program"] = json!("/bin/sh");
        service["arguments"] = json!(["-c", script]);
        for name in ["hold", "permission", "pause", "unsettled", "logs"] {
            service[name] = json!(self.path(name));
        }
        change(&mut service);
        serde_json::from_value::<Hosted>(service.clone()).expect("a service");
        self.write("service", &service.to_string());
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path(name), text).expect("written");
    }

    fn host(&self, command: &str) -> Child {
        let mut host = Command::new(HOST);
        host.arg(command).arg(self.path("service")).stdout(Stdio::piped());
        host.spawn().expect("started")
    }

    fn code(&self, command: &str) -> Option<i32> {
        self.host(command).wait().expect("ended").code()
    }

    fn log(&self) -> String {
        let files = std::fs::read_dir(self.path("logs")).expect("readable");
        let mut files: Vec<PathBuf> = files.map(|file| file.expect("a file").path()).collect();
        files.sort();
        let texts = files.iter().map(|file| std::fs::read_to_string(file).expect("text"));
        texts.collect()
    }

    /// Wait until the log holds `text`.
    fn until_logged(&self, text: &str) {
        let started = Instant::now();
        while !self.log().contains(text) {
            assert!(started.elapsed() < Duration::from_secs(20), "never: {text}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

fn signal(process: u32, name: &str) {
    let sent = Command::new("/bin/sh")
        .args(["-c", &format!("kill -{name} {process}")])
        .status();
    assert!(sent.expect("sent").success());
}

#[test]
fn prc_8_6_both_outputs_are_kept_and_the_exit_code_passes_unchanged() {
    let world = World::new("code");
    for code in [0, 7, 255] {
        world.describe(&format!("echo out{code}; echo err{code} >&2; exit {code}"), |_| {});
        assert_eq!(world.code("run"), Some(code));
        let log = world.log();
        assert!(
            log.contains(&format!("out{code}\n")) && log.contains(&format!("err{code}\n")),
            "{log}"
        );
    }
    world.describe("kill -9 $$", |_| {});
    assert_eq!(world.code("run"), Some(137));
    world.describe("", |service| service["program"] = json!("/nowhere/program"));
    assert_eq!(world.code("run"), Some(127));
    let file = std::fs::read_dir(world.path("logs")).expect("readable").next();
    let mode = file.expect("a file").expect("a file").metadata().expect("readable");
    // The group is that of `ornis`; nobody else reads it.
    assert_eq!(mode.permissions().mode() & 0o777 & !0o640, 0);
}

#[test]
fn prc_2_1_and_prc_8_6_the_stop_signal_passes_unchanged() {
    let world = World::new("signal");
    let script =
        "trap 'echo new certificate' HUP; trap 'echo stopping; exit 0' TERM; echo ready; while :; do sleep 0.01; done";
    world.describe(script, |_| {});
    let mut host = world.host("run");
    world.until_logged("ready");
    signal(host.id(), "HUP");
    world.until_logged("new certificate");
    signal(host.id(), "TERM");
    assert_eq!(host.wait().expect("ended").code(), Some(0));
    world.until_logged("stopping");
}

#[test]
fn prc_7_3_case_17_a_held_service_does_not_start_whatever_the_files_are() {
    let world = World::new("held");
    let hold = r#"{"version":1,"task":"a","services":["ceyx"]}"#;
    assert_eq!(world.code("may-start"), Some(0));
    world.write("hold", hold);
    assert_eq!(world.code("may-start"), Some(1));
    let service = ornis_service_host::arguments::read(&world.path("service")).expect("a service");
    world.write("permission", hold);
    assert!(may_start_now(&service, true));
    // One that a power cut left, before the updater of this start has settled (PRC-7.8).
    assert!(!may_start_now(&service, false));
    assert_eq!(world.code("may-start"), Some(1));
    world.write("permission", &hold.replace("\"a\"", "\"b\""));
    assert!(!may_start_now(&service, true));
    world.write("permission", hold);
    // The updater has not settled: its programs may be half replaced (PRC-5.5).
    world.write("unsettled", "");
    assert!(!may_start_now(&service, true));
    std::fs::remove_file(world.path("unsettled")).expect("removed");
    // A link to a file that says nothing, even a broken one, is no hold that was removed.
    std::fs::remove_file(world.path("hold")).expect("removed");
    symlink("/nowhere", world.path("hold")).expect("a link");
    assert_eq!(world.code("may-start"), Some(1));
    std::fs::remove_file(world.path("hold")).expect("removed");
    // A pipe that nobody writes: the check, with the rights of the system, does not wait.
    let made = Command::new("mkfifo").arg(world.path("hold")).status().expect("a pipe");
    assert!(made.success());
    assert_eq!(world.code("may-start"), Some(1));
    std::fs::remove_file(world.path("hold")).expect("removed");
    let huge = std::fs::File::create(world.path("hold")).expect("a file");
    huge.set_len(1 << 40).expect("a size");
    assert_eq!(world.code("may-start"), Some(1));
}

#[test]
fn prc_7_3_a_held_service_is_told_and_one_that_no_task_holds_starts() {
    let world = World::new("told");
    world.write("hold", "damaged");
    let output = world.host("may-start").wait_with_output().expect("ended");
    let line: Value = serde_json::from_slice(&output.stdout).expect("a log line");
    assert_eq!(line["message"], "the service ornis-ceyx is held and did not start");
    world.describe("", |service| service["held_as"] = Value::Null);
    assert_eq!(world.code("may-start"), Some(0));
}

/// The settings of IDP-4.7: the ones of the file, and never a name that the updater did not allow.
#[test]
fn idp_4_7_the_settings_of_the_file_reach_the_program_and_no_other_name_does() {
    let world = World::new("settings");
    let script = r#"echo "{\"message\":\"$PORT $DB_CONNECTION_STRING\"}""#;
    let settings = json!({
        "file": world.path("settings"), "names": ["PORT", "DB_CONNECTION_STRING"],
        "own": { "DB_CONNECTION_STRING": "of-the-updater" },
    });
    world.describe(script, |service| {
        service["settings"] = settings;
        service["probe"] = json!(["-c", "test \"$PORT\" = 8443"]);
    });
    // One that is off has no file, and never starts (IDP-4.2, case 5).
    assert_eq!(world.code("may-start"), Some(1));
    assert_eq!(world.code("run"), Some(127));
    let write = |settings: Value| world.write("settings", &json!({ "version": 1, "settings": settings }).to_string());
    write(json!({ "PORT": "8443", "DB_CONNECTION_STRING": "of-ornis" }));
    assert_eq!(world.code("may-start"), Some(0));
    assert_eq!(world.code("run"), Some(0));
    assert!(world.log().contains("8443 of-the-updater"), "{}", world.log());
    for (name, value) in [("LD_PRELOAD", "/tmp/other.so"), ("PATH", "/tmp"), ("PORT", "1\u{0}")] {
        write(json!({ name: value }));
        assert_eq!(world.code("run"), Some(127), "{name}");
    }
    for wrong in [
        "",
        "{}",
        r#"{"version":2,"settings":{}}"#,
        r#"{"version":1,"settings":{},"more":1}"#,
    ] {
        world.write("settings", wrong);
        assert_eq!(world.code("run"), Some(127), "{wrong}");
    }
}

#[test]
fn prc_2_4_a_service_is_ready_only_once_its_probe_ends_with_0() {
    let world = World::new("ready");
    let mark = world.path("mark").display().to_string();
    let probe = |service: &mut Value| service["probe"] = json!(["-c", format!("test -e {mark}")]);
    world.describe("trap 'exit 0' TERM; echo up; while :; do sleep 0.01; done", probe);
    // What an earlier run left is not the mark of this one.
    std::fs::write(world.path("logs/ornis-ceyx.ready"), "1").expect("written");
    let mut host = world.host("run");
    world.until_logged("up");
    let ready = || {
        let mut ready = Command::new(HOST);
        ready
            .arg("ready")
            .arg(world.path("service"))
            .env("MAINPID", host.id().to_string());
        ready.spawn().expect("started")
    };
    let mut waiting = ready();
    std::thread::sleep(Duration::from_millis(1200));
    assert!(waiting.try_wait().expect("asked").is_none(), "it waits");
    world.write("mark", "");
    assert_eq!(waiting.wait().expect("ended").code(), Some(0));
    // Once its service has ended, it does not wait: the services after it start (PRC-2.6).
    std::fs::remove_file(world.path("mark")).expect("removed");
    signal(host.id(), "TERM");
    assert_eq!(host.wait().expect("ended").code(), Some(0));
    assert!(!world.path("logs/ornis-ceyx.ready").exists());
    let mut late = Command::new(HOST);
    late.arg("ready")
        .arg(world.path("service"))
        .env("MAINPID", host.id().to_string());
    assert_eq!(late.status().expect("ended").code(), Some(1));
    world.describe("", |service| service["probe"] = Value::Null);
    assert_eq!(world.code("ready"), Some(0));
}

#[test]
fn prc_2_4_case_3c_the_wait_for_a_service_that_never_answers_ends_after_2_minutes() {
    let world = World::new("late");
    let service = ornis_service_host::arguments::read(&world.path("service")).expect("a service");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let started = Instant::now();
    let (longest, runs) = (Duration::from_secs(1), || true);
    let started_late = runtime.block_on(until_started(&service, None, runs, longest));
    // It runs, so it counts as started and is not stopped.
    assert!(started_late && started.elapsed() >= longest);
    assert_eq!(LONGEST_WAIT, Duration::from_secs(120));
}

#[test]
fn prc_2_4_case_3f_nothing_in_place_of_the_mark_makes_the_wait_longer() {
    let world = World::new("mark");
    let service = ornis_service_host::arguments::read(&world.path("service")).expect("a service");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let mark = service.ready_mark();
    let own = std::process::id().to_string();
    let other = world.path("other");
    std::fs::write(&other, &own).expect("written");
    let pipe = || {
        let made = Command::new("mkfifo").arg(&mark).status().expect("a pipe");
        assert!(made.success());
    };
    let link = || symlink(&other, &mark).expect("a link");
    let huge = || {
        let file = std::fs::File::create(&mark).expect("a file");
        file.set_len(1_000_000_000).expect("a size");
    };
    let longest = Duration::from_millis(600);
    for (what, put) in [("a pipe", &pipe as &dyn Fn()), ("a link", &link), ("1 GB", &huge)] {
        put();
        let (started, looks) = (Instant::now(), std::cell::Cell::new(0));
        let runs = || {
            looks.set(looks.get() + 1);
            true
        };
        assert!(runtime.block_on(until_started(&service, Some(&own), runs, longest)));
        assert!(
            started.elapsed() >= longest && started.elapsed() < longest * 5,
            "{what}"
        );
        assert!(looks.get() >= 2, "{what}: it is no mark");
        std::fs::remove_file(&mark).expect("removed");
    }
}

#[test]
fn prc_2_4_case_3f_the_mark_is_never_written_through_a_link() {
    let world = World::new("mark-link");
    world.write("other", "kept");
    let link = world.path("logs/ornis-ceyx.ready");
    // The module puts the link once it runs, and only then its probe ends with 0.
    let script = format!(
        "ln -s {} {}; echo linked; trap 'exit 0' TERM; while :; do sleep 0.01; done",
        world.path("other").display(),
        link.display()
    );
    let probe = json!(["-c", format!("test -L {}", link.display())]);
    world.describe(&script, |service| service["probe"] = probe);
    let mut host = world.host("run");
    let started = Instant::now();
    while std::fs::symlink_metadata(&link).map_or(true, |found| !found.is_file()) {
        assert!(started.elapsed() < Duration::from_secs(20), "never marked");
        std::thread::sleep(Duration::from_millis(20));
    }
    signal(host.id(), "TERM");
    assert_eq!(host.wait().expect("ended").code(), Some(0));
    assert_eq!(std::fs::read_to_string(world.path("other")).expect("readable"), "kept");
}

#[test]
fn prc_2_1_wrong_arguments_or_a_wrong_file_are_a_failure_and_not_a_hold() {
    let world = World::new("wrong");
    for arguments in [
        &[][..],
        &["run"],
        &["other", "x"],
        &["run", "/nowhere"],
        &["may-start", "/nowhere"],
    ] {
        let status = Command::new(HOST).args(arguments).status().expect("started");
        assert_eq!(status.code(), Some(255), "{arguments:?}");
    }
    world.write("service", "{}");
    assert_eq!(world.code("may-start"), Some(255));
}

/// 10 000 lines.
fn many() -> Cursor<Vec<u8>> {
    Cursor::new(
        (0..10_000)
            .flat_map(|line| format!("line {line}\n").into_bytes())
            .collect(),
    )
}

/// The log in `disk` as text.
fn text_of(disk: &SimulatedDisk) -> String {
    use ornis_durable::Disk;
    let files = disk.files().expect("readable");
    let texts = files
        .iter()
        .map(|(name, _)| disk.read(name).expect("readable").expect("a file"));
    String::from_utf8(texts.collect::<Vec<_>>().concat()).expect("text")
}

/// Keep [`many`] lines on `disk`, and how long the module had to wait for it.
fn follow(disk: &SimulatedDisk) -> (ServiceLog, Duration) {
    let clock = Box::new(FixedClock::at_unix_seconds(1_800_000_000));
    let log = ServiceLog::start(Box::new(disk.clone()), clock, "ornis-ceyx", 1 << 30);
    let started = Instant::now();
    log.follow(many()).join().expect("read");
    (log, started.elapsed())
}

#[test]
fn prc_8_6_case_19b_a_full_disk_loses_lines_never_stops_the_module_and_says_how_many() {
    let disk = SimulatedDisk::new();
    disk.fault_at(0, Fault::FillAfter(0));
    let (log, waited) = follow(&disk);
    assert!(waited < Duration::from_secs(5), "{waited:?}");
    // Every batch is refused until there is room again.
    std::thread::sleep(Duration::from_millis(500));
    disk.make_room();
    log.follow(Cursor::new(b"after\n".to_vec())).join().expect("read");
    log.end();
    let text = text_of(&disk);
    let lost = text.lines().find(|line| line.contains("lost")).expect("the count");
    let lost: Value = serde_json::from_str(lost).expect("a log line");
    let kept = text.lines().filter(|line| line.starts_with("line ")).count();
    let expected = format!("{} lines of the service ornis-ceyx were lost", 10_000 - kept);
    assert_eq!(lost["message"], expected.as_str());
    assert!(text.ends_with("after\n"));
}

#[test]
fn prc_8_6_case_19b_a_disk_that_takes_10_seconds_never_makes_the_module_wait() {
    let disk = SimulatedDisk::new();
    disk.fault_at(0, Fault::Delay(Duration::from_secs(10)));
    let (log, waited) = follow(&disk);
    assert!(waited < Duration::from_secs(5), "{waited:?}");
    // Nor does it keep the service from ending.
    let ending = Instant::now();
    log.end();
    assert!(ending.elapsed() < Duration::from_secs(8));
}

#[test]
fn prc_8_1_case_19_the_oldest_lines_are_deleted_first() {
    let world = World::new("limit");
    world.describe(
        "i=0; while [ $i -lt 20000 ]; do echo \"line $i\"; i=$((i+1)); done",
        |service| {
            service["log_bytes"] = json!(600_000);
        },
    );
    // Two runs: the second counts what the first kept.
    for _ in 0..4 {
        assert_eq!(world.code("run"), Some(0));
    }
    let log = world.log();
    assert!(log.len() <= 600_000 && log.len() > 300_000, "{}", log.len());
    assert!(log.ends_with("line 19999\n"));
    assert!(Path::new(HOST).exists());
}

#[test]
fn prc_3_2_and_prc_7_3_case_22_2_a_paused_service_does_not_start_and_a_file_that_cannot_be_read_is_a_pause() {
    let world = World::new("paused");
    let starts = || world.code("may-start") == Some(0);
    assert!(starts());
    let pause = |services: Value| json!({"version": 1, "since": "2026-12-30T10:00:00.000Z", "services": services});
    world.write("pause", &pause(json!(["accipiter"])).to_string());
    assert!(starts(), "it is not of this service");
    world.write("pause", &pause(json!(["ceyx"])).to_string());
    assert!(!starts());
    for damaged in [
        "",
        "{\"version\":2,\"since\":\"2026-12-30T10:00:00.000Z\",\"services\":[]}",
        "[]",
    ] {
        world.write("pause", damaged);
        assert!(!starts(), "{damaged:?}");
    }
    std::fs::remove_file(world.path("pause")).expect("removed");
    assert!(starts());
}

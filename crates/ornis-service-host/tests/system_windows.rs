//! Real services of invented modules under the real Service Control Manager, with their virtual
//! accounts. It installs and removes them in this computer: `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::Module;
use ornis_module::{Folder, Installation, Layout, Owner, Purpose, folders_of};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use ornis_services::{Ground, Phase, ServiceManager, Status, SystemError, WindowsGround, WindowsServices, read_mark};
use ornis_windows::{
    Allowed, JobLimits, allow, data_folder, programs_folder, service_process, start_service, view_service,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
const FIRST: Owner = Owner::Module(Module::Accipiter);
const SECOND: Owner = Owner::Module(Module::Ceyx);

fn sheet(module: &str) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", module)).expect("JSON");
    sheet["commands"]["start"] = json!(["serve", "{configuration}"]);
    sheet["commands"]["probe"] = json!(["probe", "{configuration}"]);
    sheet["commands"]["version"] = json!(["say", "the version"]);
    sheet["configuration"]["bindings"]["peer_places"] = json!([]);
    sheet["resources"]["memory_mib"] = json!(64);
    sheet["stop_seconds"] = json!(3);
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    let reader = SheetReader::new().expect("a schema");
    reader.read(&bytes).expect("a valid sheet")
}

fn layout() -> Layout {
    let (programs, data) = (programs_folder().expect("a folder"), data_folder().expect("a folder"));
    Layout::windows(&programs, &data)
}

/// The program `invented_module`, which cargo builds with the tests.
fn invented_module() -> PathBuf {
    let host = Path::new(env!("CARGO_BIN_EXE_ornis-service-host"));
    let own = std::env::current_exe().expect("a program");
    let folders = [host.parent(), own.parent().and_then(Path::parent)];
    let mut found = folders
        .into_iter()
        .flatten()
        .map(|folder| folder.join("examples/invented_module.exe"));
    found.find(|path| path.exists()).expect("the example is built")
}

/// An installation in this computer, removed when it drops.
struct World {
    installation: Installation,
    manager: WindowsServices,
}

impl World {
    fn new() -> Self {
        let layout = layout();
        let world = Self {
            // So little memory that each limit is twice its need: 128 MiB.
            installation: Installation::new(layout.clone(), vec![sheet("accipiter"), sheet("ceyx")], 1),
            manager: WindowsServices::new(layout.clone()),
        };
        let services = world.installation.services();
        world.manager.install(&services).expect("installed");
        WindowsGround.make(&folders_of(&world.installation)).expect("made");
        let row = layout.programs().join("1.0.0");
        for name in ["ornis", "accipiter", "ceyx", "services"] {
            std::fs::create_dir_all(row.join(name)).expect("a folder");
        }
        std::os::windows::fs::symlink_dir(&row, layout.current()).expect("a link");
        let copies = [
            (
                PathBuf::from(env!("CARGO_BIN_EXE_ornis-service-host")),
                Owner::Ornis,
                "ornis-service-host",
            ),
            (invented_module(), Owner::Ornis, "ornis"),
            (invented_module(), FIRST, "accipiter"),
            (invented_module(), SECOND, "ceyx"),
        ];
        for (from, owner, name) in copies {
            std::fs::copy(from, layout.program(owner, name)).expect("copied");
        }
        for service in &services {
            let hosted = serde_json::to_vec(&service.hosted).expect("JSON");
            std::fs::write(layout.hosted(&service.name), hosted).expect("written");
        }
        world.pretend_that_the_updater_started();
        world
    }

    /// The updater does not exist yet: a start that fails is a first try that ended.
    fn pretend_that_the_updater_started(&self) {
        let _it_cannot_start = start_service("ornis-updater", &[]);
        until("the updater tried", || {
            let view = view_service("ornis-updater").expect("asked").expect("a service");
            !view.is_starting
        });
    }

    /// Let `owner` try each of `lines` at its next start.
    fn configure(&self, owner: Owner, lines: &[String]) {
        let file = self.installation.layout().configuration_file(owner);
        std::fs::write(file, lines.join("\n")).expect("written");
    }

    fn start(&self, owner: Owner) {
        self.manager.start(&owner.service()).expect("started");
    }

    fn status(&self, owner: Owner) -> Status {
        self.manager.status(&owner.service()).expect("known")
    }

    fn until(&self, owner: Owner, phase: Phase) {
        let started = Instant::now();
        while self.status(owner).phase != phase {
            let log = || self.log(owner);
            assert!(
                started.elapsed() < Duration::from_secs(40),
                "never {phase:?}: {}",
                log()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn log(&self, owner: Owner) -> String {
        let folder = self.installation.layout().logs(owner);
        let files = std::fs::read_dir(folder).expect("readable");
        let mut files: Vec<PathBuf> = files.map(|file| file.expect("a file").path()).collect();
        files.retain(|path| path.extension().is_some_and(|extension| extension == "jsonl"));
        files.sort();
        let texts = files.iter().map(|file| std::fs::read_to_string(file).expect("text"));
        texts.collect()
    }

    fn until_logged(&self, owner: Owner, text: &str) {
        until(&format!("{text} in {}", self.log(owner)), || {
            self.log(owner).contains(text)
        });
    }

    fn hold(&self, services: &[&str]) -> PathBuf {
        let file = self.installation.layout().state(Owner::Ornis).join("hold.json");
        let hold = json!({ "version": 1, "task": "a", "services": services });
        std::fs::write(&file, hold.to_string()).expect("written");
        // What `ornis` does with each new file of that name (PRC-5.9).
        allow(&file, &[(r"NT SERVICE\ALL SERVICES", Allowed::Read)]).expect("allowed");
        file
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let removed = self.manager.remove(&self.installation.services());
        let _link = std::fs::remove_dir(self.installation.layout().current());
        let mut cleared = Ok(());
        for _ in 0..50 {
            // The files of a program that has just ended may be in use for a moment.
            cleared = WindowsGround.remove(&folders_of(&self.installation));
            if cleared.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        if !std::thread::panicking() {
            assert_eq!((removed, cleared), (Ok(()), Ok(())));
        }
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(40), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether the process `number` runs.
fn runs(number: u32) -> bool {
    let filter = format!("PID eq {number}");
    let output = Command::new("tasklist")
        .args(["/NH", "/FI", &filter])
        .output()
        .expect("ran");
    String::from_utf8_lossy(&output.stdout).contains(&number.to_string())
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_2_1_case_2_and_prc_2_4_case_3_the_services_start_in_order_and_stop_cleanly() {
    let world = World::new();
    let silent = world.installation.layout().configuration(FIRST).join("silent");
    std::fs::write(&silent, "").expect("written");
    world.start(FIRST);
    world.until_logged(FIRST, "started");
    world.start(SECOND);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        (world.status(FIRST).phase, world.status(SECOND).phase),
        (Phase::Starting, Phase::Starting)
    );
    assert!(!world.log(SECOND).contains("started"), "the second waits");
    std::fs::remove_file(silent).expect("removed");
    world.until(FIRST, Phase::Running);
    world.until(SECOND, Phase::Running);
    world.manager.stop(&SECOND.service()).expect("stopped");
    assert_eq!(world.log(SECOND), "started\nstopping\n");
    let stopped = Status {
        phase: Phase::Stopped,
        exit: Some(0),
    };
    assert_eq!(world.status(SECOND), stopped);
}

/// What a tool of the system says.
fn said(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().expect("ran");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_2_1_case_2b_a_service_that_was_asked_to_stop_is_not_started_again() {
    let world = World::new();
    for (how, longest) in [("stop-with 3", 5), ("stop-never", 20)] {
        world.configure(FIRST, &[how.into()]);
        world.start(FIRST);
        world.until(FIRST, Phase::Running);
        let began = Instant::now();
        world.manager.stop(&FIRST.service()).expect("stopped");
        let took = began.elapsed();
        assert!(took < Duration::from_secs(longest), "{how}: {took:?}");
        if how == "stop-never" {
            assert!(took >= Duration::from_secs(3), "it has its time: {took:?}");
        }
        // The manager would start it again after 2 seconds.
        std::thread::sleep(Duration::from_secs(5));
        assert_eq!(world.status(FIRST).phase, Phase::Stopped, "{how}");
    }
    // The end of the computer waits as long: 3 seconds and what the host takes after them.
    let key = r"HKLM\SYSTEM\CurrentControlSet\Services\ornis-accipiter";
    let time = said("reg", &["query", key, "/v", "PreshutdownTimeout"]);
    assert!(time.contains(&format!("{:#x}", 18_000)), "{time}");
    // One that runs already is no failure (PRC-5.5).
    world.configure(FIRST, &[]);
    world.start(FIRST);
    world.start(FIRST);
    world.until(FIRST, Phase::Running);
    world.start(FIRST);
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_4_case_19h_a_service_keeps_only_the_privileges_that_it_declares() {
    let world = World::new();
    for owner in [FIRST, SECOND] {
        world.configure(owner, &["run whoami /priv".into()]);
        world.start(owner);
        world.until_logged(owner, "run whoami /priv: done");
        let log = world.log(owner);
        let kept: Vec<&str> = log.split_whitespace().filter(|word| word.starts_with("Se")).collect();
        assert_eq!(kept, ["SeChangeNotifyPrivilege"], "{log}");
    }
    for (service, declared) in [
        (
            "ornis-updater",
            &["SeChangeNotifyPrivilege", "SeImpersonatePrivilege"][..],
        ),
        (
            "ornis-backup-helper",
            &[
                "SeBackupPrivilege",
                "SeChangeNotifyPrivilege",
                "SeRestorePrivilege",
                "SeTakeOwnershipPrivilege",
            ],
        ),
    ] {
        let said = said("sc.exe", &["qprivs", service]);
        let words = said.split_whitespace();
        let kept: Vec<&str> = words
            .filter(|word| word.starts_with("Se") && word.ends_with("Privilege"))
            .collect();
        assert_eq!(kept, declared, "{said}");
    }
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_2_4_case_3f_what_a_module_writes_is_read_neither_through_a_link_nor_without_a_limit() {
    let world = World::new();
    let logs = world.installation.layout().logs(FIRST);
    let mark = logs.join("mark");
    std::fs::write(&mark, "12").expect("written");
    assert_eq!(read_mark(&mark), Some(12));
    let file = std::fs::File::create(&mark).expect("made");
    file.set_len(1_000_000_000).expect("a size");
    drop(file);
    assert_eq!(read_mark(&mark), None);
    // Its folder, turned into a junction.
    let elsewhere = std::env::temp_dir().join(format!("ornis-elsewhere-{}", std::process::id()));
    std::fs::create_dir_all(&elsewhere).expect("made");
    std::fs::write(elsewhere.join("mark"), "12").expect("written");
    std::fs::remove_dir_all(&logs).expect("removed");
    junction(&logs, &elsewhere);
    assert_eq!(read_mark(&mark), None);
    // The link goes with the installation, and what it leads to stays.
    drop(world);
    assert!(elsewhere.join("mark").exists());
    std::fs::remove_dir_all(&elsewhere).expect("removed");
}

/// Make `link` a junction to `target`, as any person may.
fn junction(link: &Path, target: &Path) {
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .status()
        .expect("ran");
    assert!(status.success());
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_8_6_case_19b_when_the_host_is_killed_the_module_ends_and_starts_again() {
    let world = World::new();
    world.start(FIRST);
    world.until(FIRST, Phase::Running);
    let host = service_process("ornis-accipiter").expect("asked").expect("a process");
    let children = format!(
        "(Get-CimInstance Win32_Process -Filter 'ParentProcessId={host}' | Where-Object Name -eq 'accipiter.exe').ProcessId"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &children])
        .output()
        .expect("ran");
    let module: u32 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .expect("the module runs");
    let killed = Command::new("taskkill")
        .args(["/F", "/PID", &host.to_string()])
        .status()
        .expect("ran");
    assert!(killed.success());
    until("the module ends", || !runs(module));
    until("it starts again", || {
        let process = service_process("ornis-accipiter").expect("asked");
        world.status(FIRST).phase == Phase::Running && process.is_some_and(|process| process != host)
    });
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_9_case_19e_the_hold_is_read_with_the_real_rights() {
    let world = World::new();
    let starts = |expected: bool| {
        let before = world.log(FIRST).matches("held").count();
        world.start(FIRST);
        if expected {
            world.until(FIRST, Phase::Running);
            world.manager.stop(&FIRST.service()).expect("stopped");
        } else {
            until("it is told", || world.log(FIRST).matches("held").count() > before);
            until("it stops", || world.status(FIRST).phase == Phase::Stopped);
        }
    };
    starts(true);
    let hold = world.hold(&["accipiter"]);
    starts(false);
    // Replaced by one of another service, and by one that names it again.
    world.hold(&["ceyx"]);
    starts(true);
    world.hold(&["accipiter"]);
    starts(false);
    // One that is there and cannot be read.
    allow(&hold, &[]).expect("closed");
    world.hold(&["ceyx"]);
    allow(&hold, &[]).expect("closed");
    starts(false);
    std::fs::remove_file(&hold).expect("removed");
    // The operation of the updater, which it may only know to be there.
    let unsettled = world.installation.layout().updater().join("journal.json");
    std::fs::write(&unsettled, "{}").expect("written");
    starts(false);
    std::fs::remove_file(&unsettled).expect("removed");
    // The record of `ornis` stays closed.
    let record = world.installation.layout().state(Owner::Ornis).join("record.jsonl");
    std::fs::write(&record, "").expect("written");
    let lines = [
        format!("read {}", record.display()),
        format!("list {}", record.with_file_name("").display()),
    ];
    world.configure(FIRST, &lines);
    starts(true);
    for line in lines {
        assert!(
            world.log(FIRST).contains(&format!("{line}: refused")),
            "{}",
            world.log(FIRST)
        );
    }
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_4_case_9_sec_2_1_and_prc_5_9_case_19c_no_account_opens_what_is_of_another() {
    let world = World::new();
    let layout = world.installation.layout();
    let folders = folders_of(&world.installation);
    let mut tried = Vec::new();
    for owner in [FIRST, SECOND] {
        let of_owner = |folder: &&Folder| folder.owner == owner && folder.purpose == Purpose::Secrets;
        let folder = folders.iter().find(of_owner).expect("a secret folder");
        WindowsGround
            .write_secrets(folder, &[("keys.sessions", b"a secret")])
            .expect("written");
        let state = layout.state(owner).join("durable");
        std::fs::write(state.join("kept"), "x").expect("written");
        std::fs::write(layout.logs(owner).join("kept"), "x").expect("written");
        let read = |path: PathBuf| format!("read {}", path.display());
        let secret = folder.path.join("keys.sessions");
        let own = [
            read(secret.clone()),
            read(state.join("kept")),
            read(layout.logs(owner).join("kept")),
            read(layout.configuration_file(owner)),
        ];
        let never = [
            format!("write {}", secret.display()),
            format!("write {}", layout.configuration_file(owner).display()),
            format!("rename {}", state.display()),
            format!("rename {}", layout.state(owner).display()),
            format!("rename {}", layout.logs(owner).display()),
            format!("write {}", layout.programs().join("x").display()),
            format!("write {}", layout.data().join("x").display()),
            format!("list {}", layout.updater().display()),
            format!("list {}", layout.staging().display()),
        ];
        tried.push((owner, own, never));
    }
    let lines: Vec<String> = tried
        .iter()
        .flat_map(|(_, own, never)| own.iter().chain(never).cloned())
        .collect();
    for owner in [FIRST, SECOND] {
        world.configure(owner, &lines);
        world.start(owner);
        world.until_logged(owner, "started");
        let log = world.log(owner);
        for (of, own, never) in &tried {
            for line in own {
                let result = if *of == owner { "done" } else { "refused" };
                assert!(log.contains(&format!("{line}: {result}")), "{owner:?} {line}\n{log}");
            }
            for line in never {
                assert!(log.contains(&format!("{line}: refused")), "{owner:?} {line}\n{log}");
            }
        }
    }
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_6_1_the_job_object_has_the_limit_of_the_service() {
    let world = World::new();
    world.configure(FIRST, &["memory 50000000".into(), "memory 200000000".into()]);
    world.start(FIRST);
    // The log is written a little after the program says it: ready does not mean logged.
    world.until_logged(FIRST, "memory 200000000: ");
    let log = world.log(FIRST);
    assert!(
        log.contains("memory 50000000: done") && log.contains("memory 200000000: refused"),
        "{log}"
    );
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_6_2_case_41_the_job_object_has_the_limit_of_processes() {
    let world = World::new();
    world.configure(FIRST, &["limits".into()]);
    world.start(FIRST);
    world.until_logged(FIRST, "limits: ");
    let services = world.installation.services();
    let service = services.iter().find(|service| service.name == FIRST.service());
    let limits = JobLimits {
        memory: service.expect("a service").hosted.memory_bytes,
        processes: Some(128),
    };
    let log = world.log(FIRST);
    assert!(log.contains(&format!("{limits:?}")), "{log}");
}

/// What `ornis` waits for before it writes in a file that the module writes too.
#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn dlv_6_11_case_15s_a_service_that_the_system_starts_again_has_not_ended() {
    let world = World::new();
    let has_ended = |owner: Owner| world.manager.has_ended(&owner.service()).expect("known");
    assert!(has_ended(FIRST), "nobody started it");
    world.configure(FIRST, &[]);
    world.start(FIRST);
    world.until(FIRST, Phase::Running);
    assert!(!has_ended(FIRST), "it runs");
    world.manager.stop(&FIRST.service()).expect("stopped");
    assert!(has_ended(FIRST), "it was stopped");
    world.configure(FIRST, &["exit 3".into()]);
    world.start(FIRST);
    world.until(FIRST, Phase::Failed);
    assert!(!has_ended(FIRST), "the system starts it again");
    until("the system gives up", || has_ended(FIRST));
    assert_eq!(world.status(FIRST).phase, Phase::Failed);
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_2_6_case_3b_a_service_that_never_starts_leaves_the_others_working() {
    let world = World::new();
    world.configure(FIRST, &["exit 2".into()]);
    world.start(FIRST);
    until("its code", || world.status(FIRST).exit == Some(2));
    world.start(SECOND);
    world.until(SECOND, Phase::Running);
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_1_1_case_16_a_command_runs_as_its_module_while_the_service_is_held() {
    let world = World::new();
    world.hold(&["accipiter"]);
    start_service("ornis-accipiter", &["command", "version"]).expect("started");
    world.until_logged(FIRST, "the version");
    until("it ends", || {
        world.status(FIRST)
            == Status {
                phase: Phase::Stopped,
                exit: Some(0),
            }
    });
    // One that the sheet does not have, and other arguments.
    for wrong in [&["command", "start"][..], &["other"], &["command"]] {
        start_service("ornis-accipiter", wrong).expect("started");
        until("it is refused", || world.status(FIRST).phase == Phase::Failed);
    }
    // The service of the command itself, which runs also while the module serves.
    start_service("ornis-ceyx-version", &[]).expect("started");
    world.until_logged(SECOND, "the version");
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_9_case_19d_a_folder_of_a_person_or_a_link_stops_the_installation() {
    let layout = layout();
    let folders = folders_of(&Installation::new(layout.clone(), vec![sheet("ceyx")], 1));
    assert_eq!(WindowsGround.check(&folders), Ok(()));
    let data = layout.data().to_owned();
    std::fs::create_dir(&data).expect("made");
    let give = |to: &str| {
        let status = Command::new("icacls")
            .arg(&data)
            .args(["/setowner", to])
            .status()
            .expect("ran");
        assert!(status.success());
    };
    give("*S-1-5-32-545");
    assert_eq!(WindowsGround.check(&folders), Err(SystemError::Taken(data.clone())));
    give("*S-1-5-32-544");
    assert_eq!(WindowsGround.check(&folders), Ok(()));
    std::fs::remove_dir(&data).expect("removed");
    // A junction, which any person may make.
    let target = std::env::temp_dir();
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&data)
        .arg(&target)
        .status()
        .expect("ran");
    assert!(status.success());
    assert_eq!(WindowsGround.check(&folders), Err(SystemError::Taken(data.clone())));
    assert_eq!(WindowsGround.make(&folders), Err(SystemError::Taken(data.clone())));
    std::fs::remove_dir(&data).expect("removed");
    let _made_before = std::fs::remove_dir_all(layout.programs_parent());
}

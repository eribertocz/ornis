//! An invented installation in this computer, under the real systemd and with its real accounts.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use ornis_findings::Module;
use ornis_module::{Installation, Layout, Owner, folders_of};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use ornis_services::{Ground, LinuxGround, Phase, ServiceManager, Status, Systemd};
use serde_json::{Value, json};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

pub const SERVICE: &str = include_str!("../../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
pub const FIRST: Owner = Owner::Module(Module::Accipiter);
pub const SECOND: Owner = Owner::Module(Module::Ceyx);
/// What a module that works does: it is ready while its file `ready` is there.
pub const SERVES: &str = "trap 'exit 0' TERM; echo started; while :; do sleep 0.05; done";

/// The sheet of an invented service whose program is a script.
pub fn sheet(module: &str, script: &str) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", module)).expect("JSON");
    sheet["commands"]["start"] = json!(["-c", script]);
    sheet["commands"]["probe"] = json!(["-c", format!("test ! -e /etc/ornis/{module}/silent")]);
    sheet["configuration"]["bindings"]["peer_places"] = json!([]);
    sheet["resources"]["memory_mib"] = json!(32);
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    SheetReader::new()
        .expect("a schema")
        .read(&bytes)
        .expect("a valid sheet")
}

/// An installation in this computer, removed when it drops.
pub struct World {
    pub installation: Installation,
    pub manager: Systemd,
}

impl World {
    pub fn new(first: &str, second: &str) -> Self {
        let layout = Layout::linux(Path::new("/"));
        let sheets = vec![sheet("accipiter", first), sheet("ceyx", second)];
        let world = Self {
            // So little memory that each limit is twice its need: 64 MiB.
            installation: Installation::new(layout.clone(), sheets, 1),
            manager: Systemd::new(layout.clone()),
        };
        let services = world.installation.services();
        world.manager.install(&services).expect("installed");
        LinuxGround.make(&folders_of(&world.installation)).expect("made");
        let row = layout.programs().join("1.0.0");
        for owner in [Owner::Ornis, FIRST, SECOND] {
            std::fs::create_dir_all(row.join(owner.as_str())).expect("a folder");
        }
        std::fs::create_dir_all(row.join("services")).expect("a folder");
        symlink("1.0.0", layout.current()).expect("a link");
        let host = layout.program(Owner::Ornis, "ornis-service-host");
        std::fs::copy(env!("CARGO_BIN_EXE_ornis-service-host"), host).expect("copied");
        for owner in [FIRST, SECOND] {
            std::fs::copy("/bin/sh", layout.program(owner, owner.as_str())).expect("copied");
        }
        for name in ["ornis", "ornis-updater"] {
            let script = "#!/bin/sh\n[ \"$1\" = settle ] || exec sleep 1000\n";
            let path = layout.program(Owner::Ornis, name);
            std::fs::write(&path, script).expect("written");
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o755)).expect("a mode");
        }
        for service in &services {
            let hosted = serde_json::to_vec(&service.hosted).expect("JSON");
            std::fs::write(layout.hosted(&service.name), hosted).expect("written");
        }
        world
    }

    pub fn start(&self, owner: Owner) {
        self.manager.start(&owner.service()).expect("started");
    }

    pub fn status(&self, owner: Owner) -> Status {
        self.manager.status(&owner.service()).expect("known")
    }

    /// Wait until `owner` is in `phase`.
    pub fn until(&self, owner: Owner, phase: Phase) {
        until(&format!("{owner:?} {phase:?}"), || self.status(owner).phase == phase);
    }

    pub fn silent(&self, owner: Owner, silent: bool) {
        let file = self.installation.layout().configuration(owner).join("silent");
        if silent {
            std::fs::write(file, "").expect("written");
        } else {
            std::fs::remove_file(file).expect("removed");
        }
    }

    pub fn hold(&self, folder: Owner, file: &str, services: &[&str]) {
        let layout = self.installation.layout();
        let folder = match folder {
            Owner::Ornis => layout.state(Owner::Ornis),
            _ => layout.updater(),
        };
        let hold = json!({ "version": 1, "task": "a", "services": services });
        std::fs::write(folder.join(file), hold.to_string()).expect("written");
    }
}

impl Drop for World {
    fn drop(&mut self) {
        // The updater ends by itself once it has removed the rest; the script in its place does not, and
        // the next test would find the service running.
        let stopped = Command::new("systemctl").args(["stop", "ornis-updater"]).status();
        let is_stopped = stopped.is_ok_and(|status| status.success());
        let removed = self.manager.remove(&self.installation.services());
        let cleared = LinuxGround.remove(&folders_of(&self.installation));
        if !std::thread::panicking() {
            assert_eq!((is_stopped, removed, cleared), (true, Ok(()), Ok(())));
        }
    }
}

pub fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The processes of the service of `owner`: the host and its module.
pub fn processes(owner: Owner) -> Vec<String> {
    let name = owner.service();
    let found = Command::new("pgrep").args(["-u", name.as_str()]).output().expect("ran");
    let found = String::from_utf8(found.stdout).expect("text");
    found.lines().map(str::to_owned).collect()
}

/// Run `script` as the account of `owner`, with the groups that systemd gives to `ornis`.
pub fn as_account(owner: Owner, groups: &[u32], script: &str) -> bool {
    let users = std::fs::read_to_string("/etc/passwd").expect("readable");
    let line = users
        .lines()
        .find(|line| line.starts_with(&format!("{}:", owner.service())));
    let fields: Vec<&str> = line.expect("an account").split(':').collect();
    let (user, group): (u32, u32) = (fields[2].parse().expect("a user"), fields[3].parse().expect("a group"));
    let groups: Vec<String> = groups.iter().map(u32::to_string).collect();
    let groups = if groups.is_empty() {
        "--clear-groups".to_owned()
    } else {
        format!("--groups={}", groups.join(","))
    };
    let mut command = Command::new("setpriv");
    command.args([format!("--reuid={user}"), format!("--regid={group}"), groups]);
    command.args(["/bin/sh", "-c", script]).current_dir("/");
    command.output().expect("ran").status.success()
}

/// The group of the account of `owner`.
pub fn group_of(owner: Owner) -> u32 {
    let groups = std::fs::read_to_string("/etc/group").expect("readable");
    let line = groups
        .lines()
        .find(|line| line.starts_with(&format!("{}:", owner.service())));
    line.expect("a group")
        .split(':')
        .nth(2)
        .expect("a number")
        .parse()
        .expect("a number")
}

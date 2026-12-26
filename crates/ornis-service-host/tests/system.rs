//! Real services of invented modules under the real systemd, with their real accounts. It installs and
//! removes them in this computer: `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::{Folder, Installation, Layout, Owner, Purpose, folders_of};
use ornis_services::{Ground, Inside, LinuxGround, Phase, ServiceManager, Status, SystemError, Systemd};
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown, symlink};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use support::{FIRST, SECOND, SERVES, World, as_account, group_of, processes, sheet, until};

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_2_4_case_3_each_service_waits_until_the_one_before_is_ready() {
    let world = World::new(SERVES, SERVES);
    world.silent(FIRST, true);
    world.start(FIRST);
    world.start(SECOND);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(world.status(FIRST).phase, Phase::Starting);
    assert!(processes(SECOND).is_empty(), "the second waits");
    world.silent(FIRST, false);
    world.until(FIRST, Phase::Running);
    world.until(SECOND, Phase::Running);
    let log = world
        .installation
        .layout()
        .logs(SECOND)
        .join("ornis-ceyx-000000000001.jsonl");
    assert_eq!(std::fs::read_to_string(log).expect("a log"), "started\n");
    // Case 2, on Linux: a clean stop, with 0.
    world.manager.stop(&SECOND.service()).expect("stopped");
    let stopped = Status {
        phase: Phase::Stopped,
        exit: Some(0),
    };
    assert_eq!(world.status(SECOND), stopped);
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_8_6_case_19b_and_prc_2_1_when_the_host_is_killed_the_module_ends_and_starts_again() {
    let world = World::new(SERVES, SERVES);
    world.start(FIRST);
    world.until(FIRST, Phase::Running);
    let before = processes(FIRST);
    let kill = ["kill", "--kill-who=main", "--signal=KILL", "ornis-accipiter"];
    let status = Command::new("systemctl").args(kill).status().expect("ran");
    assert!(status.success());
    until("the module ends", || {
        let now = processes(FIRST);
        before.iter().all(|process| !now.contains(process))
    });
    world.until(FIRST, Phase::Running);
    assert!(!processes(FIRST).is_empty());
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_7_3_and_prc_7_8_case_17e_a_held_service_does_not_start_by_hand() {
    let world = World::new(SERVES, SERVES);
    world.hold(Owner::Ornis, "hold.json", &["accipiter"]);
    let starts = |starts: bool| {
        let started = Command::new("systemctl").args(["start", "ornis-accipiter"]).status();
        assert!(started.expect("ran").success());
        let phase = if starts { Phase::Running } else { Phase::Stopped };
        assert_eq!(world.status(FIRST).phase, phase);
    };
    starts(false);
    // One that is not held starts: it waits for no service that is held.
    world.start(SECOND);
    world.until(SECOND, Phase::Running);
    world.hold(FIRST, "permission.json", &["accipiter"]);
    // Only a permission of this start of the computer counts: the updater has not settled yet.
    starts(false);
    world.manager.say_settled(true).expect("said");
    starts(true);
    world.manager.stop(&FIRST.service()).expect("stopped");
    // The updater deletes the permission: held again.
    std::fs::remove_file("/var/lib/ornis/updater/permission.json").expect("removed");
    starts(false);
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_2_6_case_3b_a_service_that_never_starts_leaves_the_others_working() {
    let world = World::new("exit 2", SERVES);
    world.silent(FIRST, true);
    world.start(FIRST);
    until("its code", || world.status(FIRST).exit == Some(2));
    world.start(SECOND);
    world.until(SECOND, Phase::Running);
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_4_case_9_sec_2_1_and_prc_5_9_case_19c_no_account_opens_what_is_of_another() {
    let world = World::new(SERVES, SERVES);
    let layout = world.installation.layout();
    let folders = [FIRST, SECOND].map(|owner| {
        let of_owner = |folder: &&Folder| folder.owner == owner && folder.purpose == Purpose::Secrets;
        let folders = folders_of(&world.installation);
        let folder = folders.iter().find(of_owner).expect("a secret folder");
        LinuxGround
            .write_secrets(folder, &[("keys.sessions", b"a secret")])
            .expect("written");
        let secret = folder.path.join("keys.sessions");
        let configuration = layout.configuration_file(owner);
        assert!(as_account(
            Owner::Ornis,
            &[group_of(owner)],
            &format!("umask 027; echo x > {}", configuration.display())
        ));
        let state = layout.state(owner).join("durable");
        assert!(as_account(owner, &[], &format!("echo x > {}/kept", state.display())));
        let log = layout.logs(owner).join("log");
        assert!(as_account(
            owner,
            &[],
            &format!("umask 027; echo x > {}", log.display())
        ));
        // `ornis` reads the logs, and never a secret, even with the groups of its unit.
        assert!(as_account(
            Owner::Ornis,
            &[group_of(owner)],
            &format!("cat {}", log.display())
        ));
        assert!(!as_account(
            Owner::Ornis,
            &[group_of(owner)],
            &format!("cat {}", secret.display())
        ));
        (owner, [secret, configuration, state.join("kept"), log])
    });
    for (owner, files) in &folders {
        for reader in [Owner::Ornis, FIRST, SECOND] {
            for file in files {
                let read = as_account(reader, &[], &format!("cat {}", file.display()));
                assert_eq!(read, reader == *owner, "{reader:?} {}", file.display());
            }
        }
        // Not even its owner writes a secret, nor renames a folder of the installation.
        let secret = files[0].display();
        assert!(!as_account(*owner, &[], &format!("echo y >> {secret}")));
        for folder in [
            layout.state(*owner),
            layout.secrets(*owner),
            layout.logs(*owner),
            layout.configuration(*owner),
        ] {
            let folder = folder.display();
            assert!(
                !as_account(*owner, &[], &format!("mv {folder} {folder}.other")),
                "{folder}"
            );
        }
        assert!(!as_account(
            *owner,
            &[],
            &format!("mv {0}/durable {0}/other", layout.state(*owner).display())
        ));
        let programs = layout.programs().display();
        assert!(!as_account(*owner, &[], &format!("touch {programs}/x")));
        assert!(!as_account(*owner, &[], &format!("ls {}", layout.updater().display())));
    }
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_9_case_19d_a_folder_of_a_person_or_a_link_stops_the_installation() {
    let layout = Layout::linux(Path::new("/"));
    let folders = folders_of(&Installation::new(layout, vec![sheet("ceyx", SERVES)], 1));
    let taken = || Err(SystemError::Taken("/var/lib/ornis".into()));
    let path = Path::new("/var/lib/ornis");
    assert_eq!(LinuxGround.check(&folders), Ok(()));
    std::fs::create_dir(path).expect("made");
    assert_eq!(LinuxGround.check(&folders), Ok(()));
    std::fs::set_permissions(path, PermissionsExt::from_mode(0o777)).expect("a mode");
    assert_eq!(LinuxGround.check(&folders), taken());
    std::fs::set_permissions(path, PermissionsExt::from_mode(0o755)).expect("a mode");
    chown(path, Some(65_534), None).expect("given");
    assert_eq!(LinuxGround.check(&folders), taken());
    std::fs::remove_dir(path).expect("removed");
    symlink("/tmp", path).expect("a link");
    assert_eq!(LinuxGround.check(&folders), taken());
    // A link put there after the check is not followed either.
    assert_eq!(LinuxGround.make(&folders), taken());
    std::fs::remove_file(path).expect("removed");
    for folder in ["/opt/ornis", "/etc/ornis"] {
        let _made_before_the_link = std::fs::remove_dir_all(folder);
    }
}

/// Case 22g on Linux: what an account of the installation owns or can replace, and a closed folder.
fn chosen_by_another_spelling_or_of_an_account_is_refused(
    chosen: &Path,
    make: &dyn Fn(&Path) -> Result<(), SystemError>,
) {
    let owned = chosen.join("owned");
    std::fs::create_dir_all(owned.join("inner")).expect("made");
    let run = |program: &str, arguments: &[&str]| {
        let status = Command::new(program).args(arguments).arg(&owned).status().expect("ran");
        assert!(status.success(), "{program} {arguments:?}");
    };
    assert_eq!(make(&owned.join("inner")), Ok(()), "of the system");
    for (owner, mode) in [
        ("ornis:root", "700"),
        ("ornis-accipiter:root", "755"),
        ("root:ornis", "775"),
        ("root:root", "777"),
    ] {
        run("chown", &[owner]);
        run("chmod", &[mode]);
        for wrong in [owned.clone(), owned.join("inner")] {
            assert_eq!(make(&wrong), Err(SystemError::Taken(wrong.clone())), "{owner} {mode}");
        }
    }
    // In a folder as `/tmp` nobody moves the folder of another, but `ornis` its own.
    run("chown", &["root:root"]);
    run("chmod", &["1777"]);
    assert_eq!(make(&owned.join("inner")), Ok(()));
    assert_eq!(make(&owned), Err(SystemError::Taken(owned.clone())));
    // What `ornis` made, and what the system says is closed.
    let made = chosen.join("real/ornis-backups");
    assert_eq!(make(&made), Err(SystemError::Taken(made.clone())));
    let closed = chosen.join("closed");
    std::fs::create_dir(&closed).expect("made");
    assert_eq!(make(&closed), Err(SystemError::Taken(closed.clone())));
    // A cut after the new folder was made and before it was given: the next try ends it. One that holds
    // something is of somebody else.
    let cut = chosen.join("cut/ornis-backups");
    std::fs::create_dir_all(&cut).expect("made");
    std::fs::set_permissions(&cut, PermissionsExt::from_mode(0o700)).expect("a mode");
    std::fs::write(cut.join("file"), "").expect("written");
    assert!(make(&chosen.join("cut")).is_err());
    std::fs::remove_file(cut.join("file")).expect("removed");
    assert_eq!(make(&chosen.join("cut")), Ok(()));
    assert!(as_account(Owner::Ornis, &[], &format!("touch {}/x", cut.display())));
}

/// Case 22h: the chosen folder is replaced by a link between its opening and what is made in it.
fn a_folder_replaced_meanwhile_gives_nothing_else(chosen: &Path, services: &[ornis_module::Service]) {
    let (person, away, victim) = (chosen.join("person"), chosen.join("away"), chosen.join("victim"));
    for folder in [&person, &victim] {
        std::fs::create_dir(folder).expect("made");
    }
    let inside = Inside {
        name: "ornis-backups",
        services,
        may_be_chosen: &|_| {
            std::fs::rename(&person, &away).expect("moved");
            symlink(&victim, &person).expect("a link");
            true
        },
    };
    assert_eq!(LinuxGround.make_inside(&person, &inside), Ok(()));
    assert!(away.join("ornis-backups").exists(), "in the folder that was chosen");
    assert_eq!(std::fs::read_dir(&victim).expect("readable").count(), 0);
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_9_case_19g_the_folders_above_may_be_of_a_group_of_the_system_and_never_of_everybody() {
    let layout = Layout::linux(Path::new("/"));
    let folders = folders_of(&Installation::new(layout.clone(), Vec::new(), 1));
    let above = Path::new("/var/log");
    let before = std::fs::metadata(above).expect("readable");
    let set = |group: &str, mode: u32| {
        let status = Command::new("chgrp").arg(group).arg(above).status().expect("ran");
        assert!(status.success());
        std::fs::set_permissions(above, PermissionsExt::from_mode(mode)).expect("a mode");
    };
    let manager = Systemd::new(layout);
    let bare = Installation::new(Layout::linux(Path::new("/")), Vec::new(), 1).services();
    manager.install(&bare).expect("installed");
    set("adm", 0o775);
    assert_eq!(LinuxGround.make(&folders), Ok(()));
    LinuxGround.remove(&folders).expect("removed");
    // The group of a person, and everybody.
    for (group, mode) in [("60000", 0o775), ("adm", 0o777)] {
        set(group, mode);
        assert_eq!(LinuxGround.make(&folders), Err(SystemError::Taken(above.to_owned())));
        LinuxGround.remove(&folders).expect("removed");
    }
    set(&before.gid().to_string(), before.mode() & 0o7777);
    // What holds something is not of this installation.
    std::fs::create_dir("/etc/ornis").expect("made");
    assert_eq!(LinuxGround.check(&folders), Ok(()));
    std::fs::write("/etc/ornis/file", "kept").expect("written");
    let taken = Err(SystemError::Taken("/etc/ornis".into()));
    assert_eq!(LinuxGround.check(&folders), taken);
    std::fs::remove_dir_all("/etc/ornis").expect("removed");
    manager.remove(&bare).expect("removed");
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_4_an_account_of_a_person_named_as_a_service_stops_the_installation() {
    let manager = Systemd::new(Layout::linux(Path::new("/")));
    let services = Installation::new(Layout::linux(Path::new("/")), vec![sheet("ceyx", SERVES)], 1).services();
    assert_eq!(manager.check(&services), Ok(()));
    let run = |arguments: &[&str]| {
        let status = Command::new(arguments[0]).args(&arguments[1..]).status().expect("ran");
        assert!(status.success(), "{arguments:?}");
    };
    run(&["useradd", "--uid", "61234", "--no-create-home", "ornis-ceyx"]);
    let refused = manager.check(&services);
    run(&["userdel", "ornis-ceyx"]);
    assert_eq!(refused, Err(SystemError::Account("ornis-ceyx".into())));
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_2_case_22e_the_folder_of_the_backups_is_never_reached_through_a_link() {
    let world = World::new(SERVES, SERVES);
    let chosen = Path::new("/srv").join(format!("ornis-chosen-{}", std::process::id()));
    std::fs::create_dir_all(chosen.join("real/inner")).expect("a folder");
    symlink(chosen.join("real"), chosen.join("link")).expect("a link");
    let services = world.installation.services();
    let make = |path: &Path| {
        let inside = Inside {
            name: "ornis-backups",
            services: &services,
            may_be_chosen: &|folder| !folder.ends_with("closed"),
        };
        LinuxGround.make_inside(path, &inside)
    };
    for wrong in [
        chosen.join("link"),
        chosen.join("link/inner"),
        chosen.join("real/../real"),
        "real".into(),
    ] {
        assert_eq!(
            make(&wrong),
            Err(SystemError::Taken(wrong.clone())),
            "{}",
            wrong.display()
        );
    }
    let real = chosen.join("real");
    for _ in 0..2 {
        assert_eq!(make(&real), Ok(()));
    }
    let made = real.join("ornis-backups");
    assert!(as_account(Owner::Ornis, &[], &format!("touch {}/x", made.display())));
    assert!(!as_account(FIRST, &[], &format!("ls {}", made.display())));
    // Its unit lets `ornis` write there and nowhere else beside it, whatever the name (operation 8).
    let odd = real.join("a b%h:\"$x\\");
    std::fs::create_dir(&odd).expect("made");
    assert_eq!(make(&odd), Ok(()));
    let inside = odd.join("ornis-backups");
    world.manager.allow_folder("backups", &inside).expect("allowed");
    let program = world.installation.layout().program(Owner::Ornis, "ornis");
    let script = "#!/bin/sh\nfor folder in /srv/ornis-chosen-*/real/a*/ornis-backups /etc; do touch \"$folder/x\"; done\nexec sleep 1000\n";
    std::fs::write(program, script).expect("written");
    world.start(Owner::Ornis);
    until("it writes there", || inside.join("x").exists());
    assert!(!Path::new("/etc/x").exists());
    chosen_by_another_spelling_or_of_an_account_is_refused(&chosen, &make);
    a_folder_replaced_meanwhile_gives_nothing_else(&chosen, &services);
    // A person who put a link, or a folder of its own, where it goes.
    std::fs::remove_dir_all(&made).expect("removed");
    symlink("/etc", &made).expect("a link");
    assert!(make(&real).is_err());
    std::fs::remove_file(&made).expect("removed");
    std::fs::create_dir(&made).expect("made");
    assert!(make(&real).is_err());
    std::fs::remove_dir_all(&chosen).expect("removed");
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_6_1_case_11_a_service_over_its_limit_is_stopped_and_started_again() {
    // It takes 200 MiB, over its limit of 64 MiB, only the first time.
    let place = "/var/lib/ornis/state/accipiter/durable/once";
    let script = format!(
        "if [ ! -e {place} ]; then echo > {place}; head -c 200000000 /dev/zero | tail | wc -c; exit 3; fi; {SERVES}"
    );
    let world = World::new(&script, SERVES);
    world.start(FIRST);
    until("the first run", || Path::new(place).exists());
    let shown = |property: &str| {
        let output = Command::new("systemctl")
            .args(["show", "-p", property, "--value", "ornis-accipiter"])
            .output();
        let text = String::from_utf8(output.expect("ran").stdout).expect("text");
        text.trim().to_owned()
    };
    // The first run counts as running too, until the system stops it: only the second one stays.
    until("the second start", || {
        shown("NRestarts").parse::<u32>().is_ok_and(|starts| starts >= 1)
    });
    world.until(FIRST, Phase::Running);
    assert_eq!(shown("MemoryMax"), (64_u64 << 20).to_string());
    // It is enforced, not only written.
    let limit = std::fs::read_to_string("/sys/fs/cgroup/system.slice/ornis-accipiter.service/memory.max");
    assert_eq!(limit.expect("a limit").trim(), (64_u64 << 20).to_string());
}

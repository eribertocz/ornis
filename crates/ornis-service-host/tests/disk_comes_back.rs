//! A disk of the backups that is taken out and connected again while `ornis` runs, inside its real unit (BKP-1.7, PRC-5.2,
//! operation 8). It mounts disks and installs services in this computer: `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-services/tests/support/disk.rs"]
mod disk;
mod support;

use disk::Disk;
use ornis_module::Owner;
use ornis_services::{Ground, Inside, LinuxGround, ServiceManager};
use std::process::Command;
use support::{SERVES, World, until};

/// What a tool of the system says.
fn said(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().expect("ran");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[test]
#[ignore = "it mounts disks in this computer: `just system` runs it"]
fn bkp_1_7_case_6c_the_unit_of_ornis_sees_a_disk_that_comes_back_without_a_start() {
    let world = World::new(SERVES, SERVES);
    let disk = Disk::new("back", "mkfs.ext4");
    disk.mount_at_start();
    let services = world.installation.services();
    let inside = Inside {
        name: "ornis-backups",
        services: &services,
        may_be_chosen: &|_| true,
    };
    LinuxGround.make_inside(&disk.place, &inside).expect("made");
    let folder = disk.place.join("ornis-backups");
    world.manager.allow_folder("backups", &folder).expect("allowed");
    let (alive, refused) = (folder.join("alive"), disk.place.join("not-of-ornis"));
    let script = format!(
        "#!/bin/sh\nwhile :; do date +%s%N > {}; touch {}; sleep 0.05; done 2> /dev/null\n",
        alive.display(),
        refused.display()
    );
    std::fs::write(world.installation.layout().program(Owner::Ornis, "ornis"), script).expect("written");
    world.start(Owner::Ornis);
    let written = || std::fs::read_to_string(&alive).unwrap_or_default();
    until("it writes on the disk", || !written().is_empty());
    let process = said("systemctl", &["show", "--property=MainPID", "--value", "ornis"]);
    for _ in 0..2 {
        // It may be writing at that very moment.
        until("the disk goes", || {
            Command::new("umount")
                .arg(&disk.place)
                .status()
                .is_ok_and(|status| status.success())
        });
        // Nobody keeps the disk that is gone: its device is free.
        let file = disk.file.to_str().expect("text");
        until("the unit lets it go", || {
            said("losetup", &["--associated", file]).is_empty()
        });
        assert_eq!(
            std::fs::read_dir(&disk.place).expect("readable").count(),
            0,
            "nothing in its place"
        );
        disk.mount_at_start();
        let before = written();
        until("it writes on it again", || written() != before);
    }
    assert!(!refused.exists(), "the rights of the folder are the limit");
    assert_eq!(
        said("systemctl", &["show", "--property=MainPID", "--value", "ornis"]),
        process
    );
}

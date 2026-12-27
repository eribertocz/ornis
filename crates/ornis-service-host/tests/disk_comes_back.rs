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
use ornis_module::{Owner, folders_of};
use ornis_services::{Ground, Inside, LinuxGround, ServiceManager};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use support::{SERVES, World, until};

/// What a tool of the system says.
fn said(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().expect("ran");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Choose the folder of the backups on `disk`, and put in the place of `ornis` a program that writes there all the time:
/// the file with the instant of its last writing, and the one that only the limits of its folder keep it from making.
fn choose(world: &World, disk: &Disk) -> (PathBuf, PathBuf) {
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
    write_all_the_time(world, &alive, &refused);
    (alive, refused)
}

/// Put in the place of `ornis` a program that writes `alive`, and tries to make `refused`, all the time.
fn write_all_the_time(world: &World, alive: &Path, refused: &Path) {
    let script = format!(
        "#!/bin/sh\nwhile :; do date +%s%N > {}; touch {}; sleep 0.05; done 2> /dev/null\n",
        alive.display(),
        refused.display()
    );
    std::fs::write(world.installation.layout().program(Owner::Ornis, "ornis"), script).expect("written");
}

fn main_process() -> String {
    said("systemctl", &["show", "--property=MainPID", "--value", "ornis"])
}

/// Start `ornis` while there is no disk, and wait until it goes round without it.
fn start_without(world: &World, alive: &Path) {
    world.start(Owner::Ornis);
    until("it runs", || main_process() != "0");
    assert!(!writes(alive, Duration::from_secs(1)), "there is no disk");
}

/// Whether the program writes in `alive` within `time`.
fn writes(alive: &Path, time: Duration) -> bool {
    let (started, before) = (Instant::now(), std::fs::read_to_string(alive).unwrap_or_default());
    while started.elapsed() < time {
        if std::fs::read_to_string(alive).is_ok_and(|now| !now.is_empty() && now != before) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// What the unit of `ornis` sees mounted, and what the system does.
fn mounts() -> String {
    let own = format!("/proc/{}/mountinfo", main_process());
    let unit = said("systemctl", &["cat", "ornis"]);
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    format!(
        "{unit}\n--- in the unit\n{}\n--- outside\n{}",
        read(&own),
        read("/proc/self/mountinfo")
    )
}

/// The backup helper makes the exchange folder of `ornis` again each time it empties it (BKP-1.11).
#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn bkp_1_11_the_unit_of_ornis_writes_in_its_exchange_folder_after_it_is_made_again() {
    let world = World::new(SERVES, SERVES);
    let layout = world.installation.layout();
    let folders: Vec<_> = folders_of(&world.installation)
        .into_iter()
        .filter(|folder| folder.path == layout.exchange(Owner::Ornis))
        .collect();
    assert_eq!(folders.len(), 1);
    let (alive, refused) = (
        folders[0].path.join("alive"),
        layout.exchange(support::FIRST).join("of-ornis"),
    );
    write_all_the_time(&world, &alive, &refused);
    world.start(Owner::Ornis);
    for _ in 0..2 {
        assert!(writes(&alive, Duration::from_secs(20)), "{}", mounts());
        LinuxGround.remove(&folders).expect("removed");
        LinuxGround.make(&folders).expect("made");
    }
    assert!(!refused.exists(), "that of a module is closed to it");
}

/// A disk that was not there when `ornis` started: its unit sees it when it comes, and nobody starts anything.
#[test]
#[ignore = "it mounts disks in this computer: `just system` runs it"]
fn bkp_1_7_case_6m_the_unit_of_ornis_sees_a_disk_that_was_not_there_at_its_start() {
    let world = World::new(SERVES, SERVES);
    let disk = Disk::new("late", "mkfs.ext4");
    disk.mount_at_start();
    let (alive, refused) = choose(&world, &disk);
    disk.take_out();
    start_without(&world, &alive);
    let process = main_process();
    disk.mount_at_start();
    assert!(writes(&alive, Duration::from_secs(20)), "{}", mounts());
    assert!(!refused.exists(), "the rights of the folder are the limit");
    assert_eq!(main_process(), process);
}

/// The unit hides `/home`: a disk that comes there later is seen only from the next start of `ornis` on.
#[test]
#[ignore = "it mounts disks in this computer: `just system` runs it"]
fn bkp_1_7_case_6m_the_unit_of_ornis_sees_a_disk_that_comes_below_home_only_after_a_start() {
    let world = World::new(SERVES, SERVES);
    let disk = Disk::below("home", "late", "mkfs.ext4");
    disk.mount_at_start();
    let (alive, _) = choose(&world, &disk);
    disk.take_out();
    start_without(&world, &alive);
    disk.mount_at_start();
    assert!(!writes(&alive, Duration::from_secs(5)), "{}", mounts());
    disk::run("systemctl", &["restart", "--no-block", "ornis"]);
    assert!(writes(&alive, Duration::from_secs(20)), "{}", mounts());
}

#[test]
#[ignore = "it mounts disks in this computer: `just system` runs it"]
fn bkp_1_7_case_6c_the_unit_of_ornis_sees_a_disk_that_comes_back_without_a_start() {
    let world = World::new(SERVES, SERVES);
    let disk = Disk::new("back", "mkfs.ext4");
    disk.mount_at_start();
    let (alive, refused) = choose(&world, &disk);
    world.start(Owner::Ornis);
    let written = || std::fs::read_to_string(&alive).unwrap_or_default();
    until("it writes on the disk", || !written().is_empty());
    let process = main_process();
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
        assert!(writes(&alive, Duration::from_secs(20)), "{}", mounts());
    }
    assert!(!refused.exists(), "the rights of the folder are the limit");
    assert_eq!(main_process(), process);
}

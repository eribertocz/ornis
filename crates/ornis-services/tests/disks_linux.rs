//! The disk of the folder of the backups on the real Linux, with loop devices and the real service manager (PRC-5.2,
//! operation 8). It mounts disks and installs services, so it runs only on a computer that can be thrown away:
//! `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::{Layout, Service};
use ornis_services::{Ground, Inside, LinuxGround, ServiceManager, SystemError, Systemd, Unfit};
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(program: &str, arguments: &[&str]) {
    let output = Command::new(program).args(arguments).output().expect("ran");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{program} {arguments:?}: {said}");
}

/// A disk in a file, and the place where it is mounted.
struct Disk {
    file: PathBuf,
    place: PathBuf,
    unit: PathBuf,
}

impl Disk {
    /// A disk of 64 MiB that `make`, a program of the system, gives its format.
    fn new(name: &str, make: &str) -> Self {
        let name = format!("ornis{name}{}", std::process::id());
        let disk = Self {
            file: Path::new("/srv").join(format!("{name}.disk")),
            place: Path::new("/mnt").join(&name),
            unit: Path::new("/etc/systemd/system").join(format!("mnt-{name}.mount")),
        };
        std::fs::create_dir_all(&disk.place).expect("made");
        let file = std::fs::File::create_new(&disk.file).expect("made");
        file.set_len(64 << 20).expect("room");
        run(make, &[disk.file()]);
        disk
    }

    fn file(&self) -> &str {
        self.file.to_str().expect("text")
    }

    fn place(&self) -> &str {
        self.place.to_str().expect("text")
    }

    /// Mount it as the program of a desktop does.
    fn mount(&self) {
        run("mount", &["-o", "loop", self.file(), self.place()]);
    }

    fn unmount(&self) {
        run("umount", &[self.place()]);
    }

    /// Mount it as the configuration of the system does.
    fn mount_at_start(&self) {
        let text = format!("[Mount]\nWhat={}\nWhere={}\nOptions=loop\n", self.file(), self.place());
        std::fs::write(&self.unit, text).expect("written");
        run("systemctl", &["daemon-reload"]);
        let unit = self.unit.file_name().and_then(|name| name.to_str()).expect("a name");
        run("systemctl", &["start", unit]);
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _unmounted = Command::new("umount").arg(&self.place).status();
        for file in [&self.unit, &self.file] {
            let _removed = std::fs::remove_file(file);
        }
        // Only when nothing is mounted there.
        let _removed = std::fs::remove_dir(&self.place);
        let _read = Command::new("systemctl").arg("daemon-reload").status();
    }
}

fn make(chosen: &Path, services: &[Service]) -> Result<bool, SystemError> {
    let inside = Inside {
        name: "ornis-backups",
        services,
        may_be_chosen: &|_| true,
    };
    LinuxGround.make_inside_a_disk(chosen, &inside, true)
}

#[test]
#[ignore = "it mounts disks in this computer: `just system` runs it"]
fn prc_5_2_cases_22l_and_22m_only_a_disk_with_owners_that_is_there_at_every_start() {
    let layout = Layout::linux(Path::new("/"));
    let services = support::installation_in(layout.clone()).services();
    let manager = Systemd::new(layout);
    manager.install(&services).expect("installed");
    for (name, format) in [("exfat", "mkfs.exfat"), ("fat", "mkfs.vfat")] {
        let disk = Disk::new(name, format);
        disk.mount();
        assert_eq!(
            make(&disk.place, &services),
            Err(SystemError::Unfit(Unfit::NoOwners)),
            "{name}"
        );
        // Also when the system mounts it at every start.
        disk.unmount();
        disk.mount_at_start();
        assert_eq!(
            make(&disk.place, &services),
            Err(SystemError::Unfit(Unfit::NoOwners)),
            "{name}"
        );
        assert_eq!(
            std::fs::read_dir(&disk.place).expect("readable").count(),
            0,
            "nothing was made"
        );
    }
    let disk = Disk::new("own", "mkfs.ext4");
    disk.mount();
    let refused = Err(SystemError::Unfit(Unfit::NotMountedAtStart));
    assert_eq!(make(&disk.place, &services), refused);
    assert!(!disk.place.join("ornis-backups").exists());
    disk.unmount();
    disk.mount_at_start();
    assert_eq!(make(&disk.place, &services), Ok(true));
    assert!(disk.place.join("ornis-backups").exists());
    drop(disk);
    manager.remove(&services).expect("removed");
}

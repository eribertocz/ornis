//! The disk of the folder of the backups on the real Linux, with loop devices and the real service manager (PRC-5.2,
//! operation 8). It mounts disks and installs services, so it runs only on a computer that can be thrown away:
//! `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/disk.rs"]
mod disk;
mod support;

use disk::Disk;
use ornis_module::{Layout, Service};
use ornis_services::{Ground, Inside, LinuxGround, ServiceManager, SystemError, Systemd, Unfit};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

fn make(chosen: &Path, services: &[Service]) -> Result<bool, SystemError> {
    let inside = Inside {
        name: "ornis-backups",
        services,
        may_be_chosen: &|_| true,
    };
    LinuxGround.make_inside_a_disk(chosen, &inside, true)
}

/// The services in this computer, which go also when the test fails: the tests after it begin without them.
struct Installed(Systemd, Vec<Service>);

impl Drop for Installed {
    fn drop(&mut self) {
        let removed = self.0.remove(&self.1);
        assert!(std::thread::panicking() || removed.is_ok(), "{removed:?}");
    }
}

#[test]
#[ignore = "it mounts disks in this computer: `just system` runs it"]
fn prc_5_2_cases_22l_and_22m_only_a_disk_with_owners_that_is_there_at_every_start() {
    let layout = Layout::linux(Path::new("/"));
    let services = support::installation_in(layout.clone()).services();
    let installed = Installed(Systemd::new(layout), services);
    let Installed(manager, services) = &installed;
    manager.install(services).expect("installed");
    for (name, format) in [("exfat", "mkfs.exfat"), ("fat", "mkfs.vfat")] {
        let disk = Disk::new(name, format);
        disk.mount();
        assert_eq!(
            make(&disk.place, services),
            Err(SystemError::Unfit(Unfit::NoOwners)),
            "{name}"
        );
        // Also when the system mounts it at every start.
        disk.unmount();
        disk.mount_at_start();
        assert_eq!(
            make(&disk.place, services),
            Err(SystemError::Unfit(Unfit::NoOwners)),
            "{name}"
        );
        assert_eq!(
            std::fs::read_dir(&disk.place).expect("readable").count(),
            0,
            "nothing was made"
        );
    }
    // Another kind, whose files are all of the account that its options say, and which takes a new owner without a word:
    // that of the system when none is said, and then that of `ornis`, which owns the chosen folder too.
    let mut disk = Disk::new("ntfs", "mkfs.ntfs -F -Q");
    let ornis = ornis_services::account("ornis").expect("installed").0;
    let taken = SystemError::Taken(disk.place.clone());
    let owner = format!("uid={ornis},gid=0,");
    for (owner, refused) in [("", SystemError::Unfit(Unfit::NoOwners)), (&owner, taken)] {
        disk.options = format!("loop,{owner}umask=022");
        disk.mount_at_start();
        assert_eq!(make(&disk.place, services), Err(refused), "{owner}");
        disk.take_out();
    }
    assert!(!disk.place.join("ornis-backups").exists());
    drop(disk);
    let disk = Disk::new("own", "mkfs.ext4");
    disk.mount();
    let refused = Err(SystemError::Unfit(Unfit::NotMountedAtStart));
    assert_eq!(make(&disk.place, services), refused);
    assert!(!disk.place.join("ornis-backups").exists());
    disk.unmount();
    // A line of `fstab` with `noauto`: it is there now, and not after the next start.
    disk.mount_with_a_unit();
    assert_eq!(make(&disk.place, services), refused);
    disk.unmount();
    disk.mount_when_used();
    assert_eq!(make(&disk.place, services), Ok(true));
    drop(disk);
    let disk = Disk::new("start", "mkfs.ext4");
    disk.mount_at_start();
    assert_eq!(make(&disk.place, services), Ok(true));
    // An empty folder of the system that this did not make, on a disk that keeps its rights: it stays as it is.
    let planted = disk.place.join("ornis-backups");
    std::fs::remove_dir(&planted).expect("empty");
    std::fs::create_dir(&planted).expect("made");
    std::fs::set_permissions(&planted, std::fs::Permissions::from_mode(0o755)).expect("changed");
    assert_eq!(make(&disk.place, services), Err(SystemError::Taken(disk.place.clone())));
    let found = std::fs::metadata(&planted).expect("there");
    assert_eq!((found.uid(), found.mode() & 0o777), (0, 0o755));
    assert_eq!(std::fs::read_dir(&planted).expect("readable").count(), 0);
    std::fs::remove_dir(&planted).expect("removed");
    assert_eq!(make(&disk.place, services), Ok(true));
    // Again, now that the folder is there; and nothing is left of what was tried.
    assert_eq!(make(&disk.place, services), Ok(true));
    assert_eq!(
        std::fs::read_dir(disk.place.join("ornis-backups"))
            .expect("readable")
            .count(),
        0
    );
    assert!(disk.place.join("ornis-backups").exists());
    // The same folder again: nothing is made, and without the file that says which one it is, it may be that of another disk.
    let again = |name: &'static str| {
        let inside = Inside {
            name,
            services,
            may_be_chosen: &|_| true,
        };
        LinuxGround.give_again(&disk.place, &inside)
    };
    let refused = Err(SystemError::Taken(disk.place.clone()));
    assert_eq!(again("ornis-backups"), refused, "never used");
    let which = disk.place.join("ornis-backups/ornis-folder.json");
    std::os::unix::fs::symlink("/etc/passwd", &which).expect("linked");
    assert_eq!(again("ornis-backups"), refused, "a link");
    std::fs::remove_file(&which).expect("removed");
    std::fs::write(&which, "{}").expect("written");
    assert_eq!(again("ornis-backups"), Ok(true));
    assert_eq!(again("ornis-seals"), refused);
    assert!(!disk.place.join("ornis-seals").exists(), "nothing is made");
    // The disk is out, and its empty place is a folder of the disk of the system.
    disk.unmount();
    assert_eq!(again("ornis-backups"), refused);
    assert_eq!(std::fs::read_dir(&disk.place).expect("readable").count(), 0);
    drop(disk);
}

/// Run `program` as the account of `ornis`: whether it ended well.
fn as_ornis(program: &str, path: &Path) -> bool {
    let mut command = std::process::Command::new("setpriv");
    let account = ["--reuid=ornis", "--regid=ornis", "--clear-groups", program];
    command.args(account).arg(path);
    command
        .stdout(std::process::Stdio::null())
        .status()
        .expect("ran")
        .success()
}

#[test]
#[ignore = "it mounts disks in this computer: `just system` runs it"]
fn prc_5_2_case_29d_only_the_backups_of_another_folder_are_read_and_nothing_else_changes() {
    let layout = Layout::linux(Path::new("/"));
    let services = support::installation_in(layout.clone()).services();
    let installed = Installed(Systemd::new(layout), services);
    let Installed(manager, services) = &installed;
    manager.install(services).expect("installed");
    let let_read = |chosen: &Path| {
        let inside = Inside {
            name: "ornis-backups",
            services,
            may_be_chosen: &|_| true,
        };
        LinuxGround.let_read_backups(chosen, &inside)
    };
    // A disk that is there only now serves to read.
    let mut disk = Disk::new("read", "mkfs.ext4");
    disk.mount();
    assert_eq!(let_read(&disk.place), Ok(false));
    assert!(!disk.place.join("ornis-backups").exists(), "nothing is made");
    let folder = disk.place.join("ornis-backups");
    let closed = |mode| std::fs::Permissions::from_mode(mode);
    std::fs::create_dir(&folder).expect("made");
    let names = ["20261223T063000Z", "x", "20261224T063000Z", "20261225T063000Z"];
    let [backup, other, link, twice] = names.map(|name| folder.join(format!("ornis-backup-{name}.age")));
    let outside = disk.place.join("outside");
    for file in [&backup, &other, &outside] {
        std::fs::write(file, "x").expect("written");
        std::fs::set_permissions(file, closed(0o600)).expect("closed");
    }
    std::os::unix::fs::symlink(&outside, &link).expect("linked");
    std::fs::hard_link(&other, &twice).expect("linked");
    std::fs::set_permissions(&folder, closed(0o700)).expect("closed");
    assert!(!as_ornis("cat", &backup));
    assert_eq!(let_read(&disk.place), Ok(true));
    assert_eq!(let_read(&disk.place), Ok(true), "again");
    assert!(as_ornis("cat", &backup) && as_ornis("ls", &folder));
    for closed in [&other, &link, &twice, &outside] {
        assert!(!as_ornis("cat", closed), "{}", closed.display());
    }
    assert!(!as_ornis("rm", &backup), "only to read");
    for (path, mode) in [(&other, 0o600), (&outside, 0o600)] {
        let found = std::fs::metadata(path).expect("there");
        assert_eq!((found.uid(), found.mode() & 0o777), (0, mode));
    }
    assert_eq!(std::fs::metadata(&backup).expect("there").uid(), 0, "its owner stays");
    // One that takes no right, whatever its name, keeps it from no other one.
    let of_day = |day: u8| folder.join(format!("ornis-backup-202612{day}T063000Z.age"));
    let days = [20, 21, 22].map(of_day);
    for file in &days {
        std::fs::write(file, "x").expect("written");
        std::fs::set_permissions(file, closed(0o600)).expect("closed");
    }
    let fixed = |flag: &str| {
        let status = std::process::Command::new("chattr").arg(flag).arg(&days[1]).status();
        assert!(status.expect("ran").success());
    };
    fixed("+i");
    assert_eq!(let_read(&disk.place), Ok(true));
    assert_eq!(days.each_ref().map(|file| as_ornis("cat", file)), [true, false, true]);
    fixed("-i");
    // Nor does a disk that is only read keep the files that `ornis` reads already from it.
    std::fs::set_permissions(&days[1], closed(0o644)).expect("open");
    std::fs::set_permissions(&folder, closed(0o755)).expect("open");
    disk.unmount();
    disk.options = "loop,ro".to_owned();
    disk.mount();
    assert_eq!(let_read(&disk.place), Ok(true));
    assert!(as_ornis("cat", &days[1]));
    drop(disk);
}

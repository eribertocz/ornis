//! A disk in a file, for a computer that can be thrown away.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn run(program: &str, arguments: &[&str]) {
    let output = Command::new(program).args(arguments).output().expect("ran");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{program} {arguments:?}: {said}");
}

/// A disk in a file, and the place where it is mounted.
pub struct Disk {
    pub file: PathBuf,
    pub place: PathBuf,
    unit: PathBuf,
}

impl Disk {
    /// A disk of 64 MiB that `make`, a program of the system, gives its format.
    pub fn new(name: &str, make: &str) -> Self {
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

    pub fn file(&self) -> &str {
        self.file.to_str().expect("text")
    }

    pub fn place(&self) -> &str {
        self.place.to_str().expect("text")
    }

    /// Mount it as the program of a desktop does.
    pub fn mount(&self) {
        run("mount", &["-o", "loop", self.file(), self.place()]);
    }

    pub fn unmount(&self) {
        run("umount", &[self.place()]);
    }

    /// Mount it as the configuration of the system does.
    pub fn mount_at_start(&self) {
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

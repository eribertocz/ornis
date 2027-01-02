//! A disk in a file, for a computer that can be thrown away.
#![allow(
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a tool of the system says, for a person who reads why a test failed.
pub fn told(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output();
    let said = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    format!("--- {program} {arguments:?}\n{}\n", said.unwrap_or_default())
}

pub fn run(program: &str, arguments: &[&str]) {
    let output = Command::new(program).args(arguments).output().expect("ran");
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        // What a person would look at: the unit, what it needs, and what else failed.
        let unit = arguments.last().copied().unwrap_or_default();
        let looks: [&[&str]; 4] = [
            &["systemctl", "status", "--no-pager", "--full", unit],
            &["systemctl", "list-dependencies", "--no-pager", "--plain", unit],
            &["systemctl", "--no-pager", "--failed"],
            &["journalctl", "--no-pager", "--lines=40"],
        ];
        let seen: String = looks.iter().map(|look| told(look[0], &look[1..])).collect();
        panic!("{program} {arguments:?}: {said}\n{seen}");
    }
}

/// A disk in a file, and the place where it is mounted.
pub struct Disk {
    pub file: PathBuf,
    pub place: PathBuf,
    /// The options with which it is mounted.
    pub options: String,
    unit: PathBuf,
}

impl Disk {
    /// A disk of 64 MiB that `make`, a program of the system with its options, gives its format.
    pub fn new(name: &str, make: &str) -> Self {
        // Not in `/mnt`: a machine of CI has a disk of its own for it, which may not come.
        Self::below("srv", name, make)
    }

    /// The same, whose place is in the folder `above` of the root.
    pub fn below(above: &str, name: &str, make: &str) -> Self {
        let name = format!("ornis{name}{}", std::process::id());
        let disk = Self {
            file: Path::new("/srv").join(format!("{name}.disk")),
            place: Path::new("/").join(above).join(&name),
            options: "loop".into(),
            unit: Path::new("/etc/systemd/system").join(format!("{above}-{name}.mount")),
        };
        std::fs::create_dir_all(&disk.place).expect("made");
        let file = std::fs::File::create_new(&disk.file).expect("made");
        file.set_len(64 << 20).expect("room");
        let mut words: Vec<&str> = make.split(' ').collect();
        words.push(disk.file());
        run(words[0], &words[1..]);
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
        run("mount", &["-o", &self.options, self.file(), self.place()]);
    }

    pub fn unmount(&self) {
        run("umount", &[self.place()]);
    }

    /// Take it out, and wait until the system says that it is gone.
    pub fn take_out(&self) {
        run("systemctl", &["stop", self.unit()]);
    }

    fn unit(&self) -> &str {
        self.unit.file_name().and_then(|name| name.to_str()).expect("a name")
    }

    /// Mount it as a line of `fstab` with `noauto` does: the system has a unit for it, which nothing starts.
    pub fn mount_with_a_unit(&self) {
        let (what, place, options) = (self.file(), self.place(), &self.options);
        let text =
            format!("[Mount]\nWhat={what}\nWhere={place}\nOptions={options}\n[Install]\nWantedBy=local-fs.target\n");
        std::fs::write(&self.unit, text).expect("written");
        run("systemctl", &["daemon-reload"]);
        run("systemctl", &["start", self.unit()]);
    }

    /// Mount it as the configuration of the system does at every start.
    pub fn mount_at_start(&self) {
        self.mount_with_a_unit();
        run("systemctl", &["enable", self.unit()]);
    }

    /// Mount it when somebody uses its place, as the configuration of the system does.
    pub fn mount_when_used(&self) {
        self.mount_with_a_unit();
        self.take_out();
        let text = format!(
            "[Automount]\nWhere={}\n[Install]\nWantedBy=local-fs.target\n",
            self.place()
        );
        let automount = self.unit.with_extension("automount");
        std::fs::write(&automount, text).expect("written");
        run("systemctl", &["daemon-reload"]);
        let name = automount.file_name().and_then(|name| name.to_str()).expect("a name");
        run("systemctl", &["enable", "--now", name]);
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let automount = self.unit.with_extension("automount");
        for unit in [&automount, &self.unit].into_iter().filter(|unit| unit.exists()) {
            let name = unit.file_name().unwrap_or_default();
            let _disabled = Command::new("systemctl").args(["disable", "--now"]).arg(name).status();
        }
        let _unmounted = Command::new("umount").arg(&self.place).status();
        for file in [&automount, &self.unit, &self.file] {
            let _removed = std::fs::remove_file(file);
        }
        // Only when nothing is mounted there.
        let _removed = std::fs::remove_dir(&self.place);
        let _read = Command::new("systemctl").arg("daemon-reload").status();
    }
}

//! Two invented computers on one network, for the tests that need a second one: two network namespaces of
//! Linux joined by a cable, and nothing else. The first also has its own `/run`, `/etc` and `/usr/local`, so that nothing of the computer that runs the test changes.
//!
//! A test calls [`alone`] first. It gives `None` in the process that `cargo` started, which makes the two
//! computers, runs the same test again inside the first and removes both, also when the test fails.
//! Shared by the tests of several crates with `#[path]`.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// The variable that says that the test runs inside the first computer, with the name of the second.
const INSIDE: &str = "ORNIS_TEST_OTHER_COMPUTER";
/// The address of the first computer, where the installation is.
pub const OWN: &str = "10.98.0.2";
/// The address of the second computer.
pub const OTHER: &str = "10.98.0.1";
/// The addresses of both in a public range (RFC 5737), as if the internet were on the same cable.
pub const OWN_PUBLIC: &str = "198.51.100.2";
/// That of the second computer.
pub const OTHER_PUBLIC: &str = "198.51.100.1";
/// The name of the network adapter of both.
pub const ADAPTER: &str = "lan";

/// The computer of the test and the second one.
pub struct Computers {
    other: String,
}

fn run(program: &str, arguments: &[&str]) -> Output {
    let output = Command::new(program).args(arguments).output().expect("ran");
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{program} {arguments:?}: {said}");
    output
}

/// Run `ip` with the words of `line`.
pub fn ip(line: &str) {
    run("ip", &line.split(' ').collect::<Vec<_>>());
}

/// The two namespaces and the folder of the settings, removed when the test ends.
struct Made {
    names: [String; 2],
    folder: PathBuf,
}

impl Drop for Made {
    fn drop(&mut self) {
        for name in &self.names {
            let _removed = Command::new("ip").args(["netns", "delete", name]).output();
        }
        let _removed = std::fs::remove_dir_all(&self.folder);
    }
}

/// What the first computer does before the test: its own `/etc` and `/usr/local`, which begin as those of
/// this computer and whose changes stay in the memory of `$1`, and its own `/run`.
const SETTINGS: &str = "set -e
mount --make-rprivate /
mount -t tmpfs tmpfs \"$1\"
for name in etc usr/local; do
  mkdir -p \"$1/$name/new\" \"$1/$name/work\"
  mount -t overlay overlay -o \"lowerdir=/$name,upperdir=$1/$name/new,workdir=$1/$name/work\" \"/$name\"
done
mkdir \"$1/netns\"
mount --rbind /run/netns \"$1/netns\"
mount -t tmpfs tmpfs /run
mkdir /run/netns
mount --rbind \"$1/netns\" /run/netns
program=$2
shift 2
exec \"$program\" \"$@\"";

fn made() -> Made {
    // The tests of one program run at the same time.
    static LAST: AtomicU32 = AtomicU32::new(0);
    let number = format!("{}-{}", std::process::id(), LAST.fetch_add(1, Ordering::Relaxed));
    let names = ["a", "b"].map(|side| format!("ornis-{number}-{side}"));
    let folder = std::env::temp_dir().join(format!("ornis-computers-{number}"));
    std::fs::create_dir_all(&folder).expect("a folder");
    let made = Made { names, folder };
    let [own, other] = &made.names;
    for name in [own, other] {
        ip(&format!("netns add {name}"));
        ip(&format!("-n {name} link set lo up"));
    }
    ip(&format!(
        "-n {own} link add {ADAPTER} type veth peer name {ADAPTER} netns {other}"
    ));
    for (name, addresses) in [(own, [OWN, OWN_PUBLIC]), (other, [OTHER, OTHER_PUBLIC])] {
        for address in addresses {
            ip(&format!("-n {name} address add {address}/24 dev {ADAPTER}"));
        }
        ip(&format!("-n {name} link set {ADAPTER} multicast on up"));
    }
    for name in [own, other] {
        // A program that starts before the cable carries anything leaves the adapter out.
        let is_up = || {
            let shown = run("ip", &["-n", name, "link", "show", ADAPTER]).stdout;
            String::from_utf8_lossy(&shown).contains("state UP")
        };
        while !is_up() {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    ip(&format!("-n {own} route add default via {OTHER}"));
    ip(&format!("-n {other} route add default via {OWN}"));
    made
}

/// The two computers, for the test `test`, given by its whole name; `None` when both were made, the test
/// ran inside the first one and passed: there is nothing more to do.
pub fn alone(test: &str) -> Option<Computers> {
    if let Ok(other) = std::env::var(INSIDE) {
        return Some(Computers { other });
    }
    let made = made();
    let program = std::env::current_exe().expect("a program");
    let [own, other] = &made.names;
    let status = Command::new("ip")
        .args(["netns", "exec", own, "unshare", "--mount", "sh", "-c", SETTINGS, "sh"])
        .arg(&made.folder)
        .arg(program)
        .args(["--ignored", "--exact", "--nocapture", "--test-threads=1", test])
        .env(INSIDE, other)
        .status()
        .expect("ran");
    assert!(status.success(), "{test} inside the first computer");
    None
}

impl Computers {
    /// A command of the second computer.
    pub fn on_other(&self, program: &str) -> Command {
        let mut command = Command::new("ip");
        command
            .args(["netns", "exec", &self.other, program])
            .stdin(Stdio::null());
        command
    }

    /// Run `ip` of the second computer with the words of `line`.
    pub fn ip_of_other(&self, line: &str) {
        ip(&format!("-n {} {line}", self.other));
    }

    /// Whether a connection of the second computer to `port` of `address` is accepted within a second.
    pub fn arrives(&self, address: &str, port: u16) -> bool {
        let script = format!("exec 3<>/dev/tcp/{address}/{port}");
        let tried = self.on_other("timeout").args(["1", "bash", "-c", &script]).output();
        tried.expect("ran").status.success()
    }
}

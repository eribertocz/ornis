//! The rights of the files (PRC-7.4), in a program of their own because this test starts another
//! process. Between its fork and its exec, that process has a copy of every open file of the program
//! that starts it: a lock that another test releases in that instant stays held until the exec.
#![cfg(unix)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_durable::{Disk, FileName, Sync, SystemDisk, replace};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn name(text: &str) -> FileName {
    FileName::new(text).expect("a file name")
}

fn new_folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _absent = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// The folder of [`prc_7_4_the_files_are_private_whatever_the_mask`], for the process it starts.
const PRIVATE_FOLDER: &str = "ORNIS_TEST_PRIVATE_FOLDER";

/// The process with another mask: this program running only this test, with its folder given.
#[test]
fn writes_its_files_when_it_is_the_process_with_another_mask() {
    let Ok(folder) = std::env::var(PRIVATE_FOLDER) else {
        return;
    };
    let disk = SystemDisk::new(folder);
    disk.write(&name("written"), b"x").expect("written");
    disk.append(&name("added"), b"x", Sync::Later).expect("added");
    disk.append(&name("older"), b"x", Sync::Durable).expect("added");
    replace(&disk, &name("replaced"), b"x").expect("replaced");
    drop(disk.lock(&name("lock")).expect("no failure"));
    let files = ["read", "linked", "absent"].map(name);
    disk.keep_private(&files).expect("private");
}

#[test]
fn prc_7_4_the_files_are_private_whatever_the_mask() {
    let mode = |path: &std::path::Path| std::fs::metadata(path).expect("there").permissions().mode() & 0o777;
    let set = |path: &std::path::Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("changed");
    };
    for mask in ["000", "022", "777"] {
        let folder = new_folder(&format!("private-{mask}"));
        for file in ["older", "read", "other"] {
            std::fs::write(folder.join(file), b"x").expect("written");
            set(&folder.join(file), 0o644);
        }
        std::os::unix::fs::symlink("other", folder.join("linked")).expect("a link");
        set(&folder, 0o755);
        let script =
            format!("umask {mask}; exec \"$0\" --exact writes_its_files_when_it_is_the_process_with_another_mask");
        let status = std::process::Command::new("sh")
            .args(["-c", &script])
            .arg(std::env::current_exe().expect("this program"))
            .env(PRIVATE_FOLDER, &folder)
            .stdout(std::process::Stdio::null())
            .status();
        assert!(status.expect("it runs").success(), "{mask}");
        assert_eq!(mode(&folder), 0o700, "{mask}");
        for file in ["written", "added", "older", "replaced", "lock", "read"] {
            assert_eq!(mode(&folder.join(file)), 0o600, "{mask} {file}");
        }
        assert_eq!(mode(&folder.join("other")), 0o644, "not through a link");
    }
    // A right that the account itself lacks is not given back.
    let folder = new_folder("private-closed");
    set(&folder, 0o555);
    SystemDisk::new(&folder).keep_private(&[]).expect("private");
    assert_eq!(mode(&folder), 0o500);
    set(&folder, 0o700);
}

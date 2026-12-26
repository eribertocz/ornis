//! A folder where a module writes too (DLV-6.11): whatever it puts there, and whenever, nothing outside is read nor changed.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_services::SharedFolder;
use std::path::{Path, PathBuf};

const NAME: &str = "module.toml";
const BESIDE: &str = ".new-module.toml";
const LIMIT: u64 = 100;
const SECRET: &str = "of the system";

/// The folder of a module, and one of the system beside it with a file.
struct World {
    root: PathBuf,
    own: PathBuf,
    system: PathBuf,
}

impl World {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ornis-shared-{}-{test}", std::process::id()));
        let _earlier = std::fs::remove_dir_all(&root);
        let (own, system) = (root.join("own"), root.join("system"));
        for folder in [&own, &system] {
            std::fs::create_dir_all(folder).expect("a folder");
        }
        std::fs::write(system.join(NAME), SECRET).expect("written");
        Self { root, own, system }
    }

    fn open(&self) -> SharedFolder {
        SharedFolder::open(&self.own).expect("open")
    }

    /// Whether nothing of the system changed.
    fn is_untouched(&self) -> bool {
        let found: Vec<_> = std::fs::read_dir(&self.system)
            .expect("readable")
            .map(|file| file.expect("a file").file_name())
            .collect();
        found == [NAME] && std::fs::read_to_string(self.system.join(NAME)).expect("readable") == SECRET
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.root);
    }
}

#[cfg(unix)]
fn link(to: &Path, path: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, path)
}

#[cfg(windows)]
fn link(to: &Path, path: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(to, path)
}

#[test]
fn dlv_6_11_a_file_is_replaced_whole_and_one_that_is_too_large_is_not_read() {
    let world = World::new("whole");
    let folder = world.open();
    assert_eq!(folder.read(NAME, LIMIT).expect("readable"), None);
    // What a cut left is no obstacle.
    std::fs::write(world.own.join(BESIDE), "half").expect("written");
    for text in ["one", "another"] {
        folder.replace(NAME, text.as_bytes()).expect("written");
        assert_eq!(folder.read(NAME, LIMIT).expect("readable"), Some(text.into()));
    }
    assert!(!world.own.join(BESIDE).exists());
    std::fs::write(world.own.join(NAME), [b'x'; LIMIT as usize + 1]).expect("written");
    assert!(folder.read(NAME, LIMIT).is_err());
    std::fs::remove_file(world.own.join(NAME)).expect("removed");
    std::fs::create_dir(world.own.join(NAME)).expect("a folder");
    assert!(folder.read(NAME, LIMIT).is_err());
}

/// The mode with which the module may write in its own file.
#[cfg(unix)]
#[test]
fn dlv_6_11_the_group_of_the_folder_reads_and_writes_the_file_and_nobody_else() {
    use std::os::unix::fs::PermissionsExt;
    let world = World::new("mode");
    world.open().replace(NAME, b"x").expect("written");
    let mode = world.own.join(NAME).metadata().expect("readable").permissions().mode();
    assert_eq!(mode & 0o777, 0o660);
}

/// Case 15q, the link. On Windows only an administrator makes one.
#[test]
#[cfg_attr(
    windows,
    ignore = "it makes a link, which needs an administrator: the job of CI runs it"
)]
fn dlv_6_11_case_15q_a_link_is_neither_read_nor_followed() {
    let world = World::new("link");
    let folder = world.open();
    let target = world.system.join(NAME);
    link(&target, &world.own.join(NAME)).expect("a link");
    link(&target, &world.own.join(BESIDE)).expect("a link");
    assert!(folder.read(NAME, LIMIT).is_err());
    folder.replace(NAME, b"of the module").expect("written");
    assert!(world.is_untouched());
    assert_eq!(
        folder.read(NAME, LIMIT).expect("readable"),
        Some(b"of the module".to_vec())
    );
}

/// Case 15q, the link that comes in the middle: the module changes what is there without rest while `ornis` works.
#[cfg(unix)]
#[test]
fn dlv_6_11_case_15q_a_link_that_comes_in_the_middle_is_not_followed() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let world = World::new("race");
    let folder = world.open();
    let is_over = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for name in [NAME, BESIDE] {
            let (path, target, is_over) = (world.own.join(name), world.system.join(NAME), &is_over);
            scope.spawn(move || {
                while !is_over.load(Ordering::Relaxed) {
                    let _maybe = std::fs::remove_file(&path);
                    let _maybe = link(&target, &path);
                }
            });
        }
        for _ in 0..3_000 {
            let read = folder.read(NAME, LIMIT);
            assert!(!read.is_ok_and(|read| read == Some(SECRET.into())), "it was followed");
            // It may fail: what it never does is to write somewhere else.
            let _maybe = folder.replace(NAME, b"of the module");
        }
        is_over.store(true, Ordering::Relaxed);
    });
    assert!(world.is_untouched());
}

/// The folder itself is a link, or becomes one once it is open.
#[cfg(unix)]
#[test]
fn dlv_6_11_a_folder_that_is_a_link_is_not_opened_and_one_that_becomes_a_link_is_not_followed() {
    let world = World::new("folder");
    let folder = world.open();
    std::fs::rename(&world.own, world.root.join("moved")).expect("renamed");
    link(&world.system, &world.own).expect("a link");
    assert!(SharedFolder::open(&world.own).is_err());
    folder.replace(NAME, b"of the module").expect("written where it was");
    assert!(world.is_untouched());
}

/// The same on Windows, where an account may turn an empty folder of its own into a link of another kind.
#[cfg(windows)]
#[test]
fn dlv_6_11_a_folder_that_is_a_link_is_not_opened() {
    let world = World::new("junction");
    std::fs::remove_dir(&world.own).expect("removed");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&world.own, &world.system])
        .output();
    assert!(made.expect("ran").status.success());
    assert!(SharedFolder::open(&world.own).is_err());
    assert!(world.is_untouched());
    std::fs::remove_dir(&world.own).expect("removed");
}

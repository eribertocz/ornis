//! The folders of a real Windows, with what only they can hold (PRC-5.6): the exchange folder needs the accounts of real
//! services, and is tried with them.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/folders.rs"]
mod folders;

use folders::{Entry, folder, read, read_while};
use ornis_backup::BackupError;
use ornis_backup_helper::SystemPlaces;
use ornis_module::Purpose;
use ornis_services::{Ground, WindowsGround};
use ornis_windows::{file_privileges_in_use, put_file_privileges_out_of_use};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ornis-places-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join(r"place\folder")).expect("made");
        std::fs::create_dir_all(root.join("secrets")).expect("made");
        std::fs::write(root.join(r"secrets\key"), "SECRET").expect("written");
        std::fs::write(root.join(r"place\folder\key"), "plain!").expect("written");
        // The system may give the temporary folder by its short name.
        Self(std::fs::canonicalize(root).expect("there"))
    }

    fn read(&self) -> Result<Vec<Entry>, BackupError> {
        let place = folder(self.0.join("place"), Purpose::Place(None));
        read(&SystemPlaces::new(Arc::new(WindowsGround)), &place)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

/// `path` without the prefix of a path without a limit, which the tools of the system do not take.
fn plain(path: &Path) -> String {
    path.display().to_string().trim_start_matches(r"\\?\").to_owned()
}

/// Make `link` a junction to `target`, as any account may.
fn junction(link: &Path, target: &Path) -> bool {
    let made = Command::new("cmd")
        .args(["/C", "mklink", "/J", &plain(link), &plain(target)])
        .output();
    made.is_ok_and(|made| made.status.success())
}

#[test]
fn prc_5_6_case_15_a_junction_and_a_second_name_are_refused_by_their_names() {
    let world = World::new("hostile");
    let plain = vec![("folder/key".to_owned(), Some(b"plain!".to_vec()))];
    assert_eq!(world.read(), Ok(plain));
    let planted = world.0.join(r"place\folder\planted");
    let refused = Err(BackupError::Content("folder/planted".into()));
    assert!(junction(&planted, &world.0.join("secrets")));
    assert_eq!(world.read(), refused);
    std::fs::remove_dir(&planted).expect("removed");
    std::fs::hard_link(world.0.join(r"secrets\key"), &planted).expect("a name");
    assert_eq!(world.read(), refused);
}

/// An account that was taken over exchanges a folder for a junction, as fast as it can, while it is read.
#[test]
fn prc_5_6_a_junction_swapped_during_the_read_never_gives_the_file_of_another() {
    let world = World::new("swapped");
    let (own, aside) = (world.0.join(r"place\folder"), world.0.join("aside"));
    let is_over = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !is_over.load(Ordering::SeqCst) {
                // While the folder is held open nobody moves it.
                if std::fs::rename(&own, &aside).is_err() {
                    continue;
                }
                let is_linked = junction(&own, &world.0.join("secrets"));
                while is_linked && std::fs::remove_dir(&own).is_err() {}
                while std::fs::rename(&aside, &own).is_err() {}
            }
        });
        let seen: Vec<_> = (0..300).filter_map(|_| world.read().ok()).flatten().collect();
        is_over.store(true, Ordering::SeqCst);
        // Only now, because the other end waits for the end.
        let is_plain = |(_, content): &Entry| content.as_deref() != Some(b"SECRET");
        assert!(seen.iter().all(is_plain), "{seen:?}");
    });
}

fn icacls(path: &Path, arguments: &[&str]) {
    let output = Command::new("icacls")
        .arg(plain(path))
        .args(arguments)
        .output()
        .expect("ran");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
}

/// An account owns what it makes, and may deny it to everybody (PRC-5.4).
#[test]
fn prc_5_4_a_folder_and_a_file_that_deny_everybody_are_read_and_deleted() {
    let world = World::new("denied");
    let folder = world.0.join(r"place\folder");
    // An account may also say that its files are only to be read.
    for path in [folder.join("key"), folder.clone()] {
        let marked = Command::new("attrib")
            .arg("+R")
            .arg(plain(&path))
            .status()
            .expect("ran");
        assert!(marked.success());
    }
    for path in [folder.join("key"), folder.clone()] {
        icacls(&path, &["/inheritance:r", "/deny", "*S-1-1-0:(F)"]);
    }
    // The shell that starts the tests may be one that puts the privileges in use, and what it starts has them so.
    let before = file_privileges_in_use().expect("asked");
    let is_read_before = std::fs::read_dir(&folder).is_ok();
    assert_eq!(is_read_before, before.contains(&"SeBackupPrivilege"), "{before:?}");
    put_file_privileges_out_of_use().expect("done");
    assert_eq!(file_privileges_in_use().expect("asked"), Vec::<&str>::new());
    assert!(
        std::fs::read_dir(&folder).is_err() && std::fs::read(folder.join("key")).is_err(),
        "nobody reads it"
    );
    assert!(std::fs::remove_file(folder.join("key")).is_err(), "nor deletes it");
    let plain = vec![("folder/key".to_owned(), Some(b"plain!".to_vec()))];
    assert_eq!(world.read(), Ok(plain));
    let place = the_place(&world);
    assert_eq!(WindowsGround.bytes_in(&place.path), Ok(6));
    assert!(std::fs::read_dir(&folder).is_err(), "they ended with each opening");
    assert_eq!(WindowsGround.remove(std::slice::from_ref(&place)), Ok(()));
    assert!(!place.path.exists());
}

fn the_place(world: &World) -> ornis_module::Folder {
    folder(world.0.join("place"), Purpose::Place(None))
}

/// Case 6l of `backup.md`.
#[test]
fn bkp_2_10_case_6l_a_file_written_again_while_it_is_read_fails_naming_it() {
    let world = World::new("changed");
    let path = world.0.join(r"place\folder\key");
    let places = SystemPlaces::new(Arc::new(WindowsGround));
    let change = || {
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "after!").expect("written");
    };
    let refused = Err(BackupError::Content("folder/key".into()));
    assert_eq!(read_while(&places, &the_place(&world), &change), refused);
}

/// As deep as a path of 4 096 bytes may be, on the small stack of a thread.
#[test]
fn prc_5_6_the_deepest_folder_is_read_and_emptied() {
    let world = World::new("deep");
    let place = the_place(&world);
    std::fs::remove_dir_all(place.path.join("folder")).expect("removed");
    let levels = 2000;
    let mut deep = place.path.clone();
    for _ in 0..levels {
        deep.push("d");
        std::fs::create_dir(&deep).expect("made");
    }
    assert_eq!(world.read(), Ok(vec![(vec!["d"; levels].join("/"), None)]));
    assert_eq!(WindowsGround.bytes_in(&place.path), Ok(0));
    assert_eq!(WindowsGround.remove(std::slice::from_ref(&place)), Ok(()));
    assert!(!place.path.exists());
}

/// Names that the short form of a path takes for others: each folder is itself.
#[test]
fn prc_5_6_names_that_end_in_a_dot_or_a_space_are_counted_and_deleted_as_what_they_are() {
    let world = World::new("dots");
    let place = the_place(&world);
    for (name, bytes) in [("a", 1), ("a.", 20), ("a ", 300)] {
        // The path of the world has the prefix with which the system takes a name as it is.
        std::fs::create_dir(place.path.join(name)).expect("made");
        std::fs::write(place.path.join(name).join("copy"), vec![7; bytes]).expect("written");
    }
    assert_eq!(WindowsGround.bytes_in(&place.path), Ok(321 + 6));
    assert!(matches!(world.read(), Err(BackupError::Name(_))), "they do not travel");
    assert_eq!(WindowsGround.remove(std::slice::from_ref(&place)), Ok(()));
    assert!(!place.path.exists());
}

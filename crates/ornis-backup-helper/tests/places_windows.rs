//! The folders of a real Windows, with what only they can hold (PRC-5.6): the exchange folder needs the accounts of real
//! services, and is tried with them.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/folders.rs"]
mod folders;

use folders::{Entry, folder, read};
use ornis_backup::BackupError;
use ornis_backup_helper::SystemPlaces;
use ornis_module::Purpose;
use ornis_services::WindowsGround;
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

/// Make `link` a junction to `target`, as any account may.
fn junction(link: &Path, target: &Path) -> bool {
    // The tool of the system does not take the prefix of a path without a limit.
    let plain = |path: &Path| path.display().to_string().trim_start_matches(r"\\?\").to_owned();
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

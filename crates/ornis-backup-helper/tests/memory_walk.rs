//! How much memory the real walk takes, and the count before it, through a folder that a module filled with more than a
//! manifest names (BKP-2.10). This file has one test, because what is measured is the whole process.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/folders.rs"]
mod folders;

use folders::folder;
use ornis_backup::BackupError;
use ornis_backup_helper::{Places, SystemPlaces};
use ornis_module::Purpose;
use ornis_services::LinuxGround;
use std::sync::Arc;

/// Less than half of `MemoryMax` of the unit.
const LIMIT: u64 = 200 << 20;

/// The most memory that this process has had, in bytes.
fn most_memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("readable");
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let kibibytes = line.and_then(|line| line.trim().strip_suffix(" kB"));
    kibibytes
        .and_then(|number| number.parse::<u64>().ok())
        .expect("a number")
        * 1024
}

#[test]
#[ignore = "it makes 200 000 folders in the temporary folder: `just system` runs it"]
fn bkp_2_10_case_6k_the_real_walk_and_the_count_stop_at_the_limit_and_name_the_module() {
    let root = std::env::temp_dir().join(format!("ornis-walk-{}", std::process::id()));
    std::fs::create_dir(&root).expect("made");
    // Long names reach the limit with fewer folders.
    let long = "d".repeat(240);
    for number in 0..200_000 {
        std::fs::create_dir(root.join(format!("{number:06}{long}"))).expect("made");
    }
    let places = SystemPlaces::new(Arc::new(LinuxGround), |_| Some((0, 0)));
    let place = folder(root.clone(), Purpose::Place(None));
    let refused = Err(BackupError::Files("ceyx".into()));
    let counted = places.bytes(&place).map(drop);
    let mut visited = 0;
    let walked = places.read(&place, &|_| false, &mut |_, _| {
        visited += 1;
        Ok(())
    });
    std::fs::remove_dir_all(&root).expect("removed");
    assert_eq!((counted, walked, visited), (refused.clone(), refused, 0));
    let most = most_memory();
    assert!(most < LIMIT, "{most} bytes of memory");
}

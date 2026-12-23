//! The door of the durable files: one suite for every implementation (ARC-2.2), and the atomic
//! replacement of a file (PRC-7.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_durable::{Disk, DiskError, Fault, FileName, SimulatedDisk, Sync, SystemDisk, replace};
use ornis_durable::{Room, RoomSource, SimulatedRoom, SystemRoom};
use std::path::PathBuf;
use std::time::Duration;

fn name(text: &str) -> FileName {
    FileName::new(text).expect("a file name")
}

fn new_folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _absent = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// What every folder of a disk keeps.
fn conformance(disk: &dyn Disk) {
    let (first, second) = (name("first.json"), name("second.json"));
    assert_eq!(disk.read(&first), Ok(None));
    disk.write(&first, b"one two").expect("written");
    disk.write(&first, b"three").expect("written again");
    disk.append(&first, b" four", Sync::Durable).expect("added");
    disk.append(&second, b"five", Sync::Later).expect("created");
    assert_eq!(disk.read(&first), Ok(Some(b"three four".to_vec())));
    assert_eq!(disk.files(), Ok(vec![(first.clone(), 10), (second.clone(), 4)]));

    disk.truncate(&first, 5).expect("cut");
    disk.truncate(&first, 50).expect("a cut beyond the end changes nothing");
    assert_eq!(disk.read(&first), Ok(Some(b"three".to_vec())));
    disk.rename(&first, &second).expect("renamed over another");
    assert_eq!(disk.files(), Ok(vec![(second.clone(), 5)]));
    assert!(disk.rename(&first, &second).is_err());
    assert!(disk.truncate(&first, 0).is_err());

    disk.remove(&second).expect("removed");
    disk.remove(&second).expect("an absent file is no error");
    let lock = name("lock");
    let held = disk.lock(&lock).expect("no failure").expect("the lock");
    assert!(disk.lock(&lock).expect("no failure").is_none());
    drop(held);
    assert!(disk.lock(&lock).expect("no failure").is_some());
    assert!(disk.lock(&lock).expect("no failure").is_some());
}

#[test]
fn arc_2_2_every_disk_passes_the_same_suite() {
    conformance(&SimulatedDisk::new());
    conformance(&SystemDisk::new(new_folder("conformance")));
}

/// What every source of the room of a disk keeps.
fn room_conformance(source: &dyn RoomSource) {
    let room = source.room().expect("the room is read");
    assert!(room.free > 0 && room.free <= room.total, "{room:?}");
}

#[test]
fn arc_2_2_every_source_of_room_passes_the_same_suite() {
    let folder = new_folder("room");
    room_conformance(&SystemRoom::new(&folder));
    assert_eq!(SystemRoom::new(folder.join("absent")).room(), Err(DiskError::Missing));
    let simulated = SimulatedRoom::new(Room { free: 1, total: 2 });
    room_conformance(&simulated);
    simulated.set(Err(DiskError::Missing));
    assert_eq!(simulated.room(), Err(DiskError::Missing));
}

#[test]
fn arc_2_2_a_file_name_never_leaves_its_folder() {
    for text in [
        "", ".", "..", "../a", "a/b", "a\\b", "C:", "a.", ".a", "a b", "\u{e1}", "a\0",
    ] {
        assert_eq!(FileName::new(text), None, "{text:?}");
    }
    assert_eq!(name("record-head.json").as_str(), "record-head.json");
}

#[test]
fn arc_2_2_a_folder_that_does_not_exist_is_an_error() {
    let disk = SystemDisk::new(new_folder("missing").join("absent"));
    assert_eq!(disk.write(&name("a"), b"x"), Err(DiskError::Missing));
    assert_eq!(disk.files(), Err(DiskError::Missing));
}

/// The disk after a replacement of `old` by `new` that met `fault` at its call `call`.
fn replaced_with(call: usize, fault: Fault) -> (SimulatedDisk, Result<(), DiskError>) {
    let disk = SimulatedDisk::new();
    disk.write(&name("state.json"), b"old").expect("written");
    disk.fault_at(call, fault);
    let result = replace(&disk, &name("state.json"), b"the new content");
    (disk, result)
}

#[test]
fn prc_7_1_after_a_cut_at_any_byte_a_file_is_the_old_or_the_new_one() {
    let mut seen = [false, false];
    for call in 0..2 {
        for bytes in 0..=16 {
            let (disk, result) = replaced_with(call, Fault::CutAfter(bytes));
            assert!(result.is_err());
            disk.start_again();
            let content = disk.read(&name("state.json")).expect("readable").expect("a file");
            let new = content == b"the new content";
            assert!(new || content == b"old", "call {call}, byte {bytes}: {content:?}");
            seen[usize::from(new)] = true;
            replace(&disk, &name("state.json"), b"later").expect("the next one works");
            assert_eq!(disk.files().expect("files").len(), 1);
        }
    }
    assert_eq!(seen, [true, true]);
}

#[test]
fn prc_8_3_a_full_disk_leaves_the_old_file_and_no_rest() {
    for bytes in 0..=15 {
        let (disk, result) = replaced_with(0, Fault::FillAfter(bytes));
        assert_eq!(result, Err(DiskError::Full));
        assert_eq!(disk.files(), Ok(vec![(name("state.json"), 3)]));
        assert_eq!(replace(&disk, &name("state.json"), b"x"), Err(DiskError::Full));
        disk.make_room();
        assert_eq!(replace(&disk, &name("state.json"), b"x"), Ok(()));
    }
}

#[test]
fn arc_4_4_a_call_that_fails_or_waits_leaves_a_whole_file() {
    for call in 0..2 {
        let (disk, result) = replaced_with(call, Fault::Fail);
        assert!(result.is_err());
        assert_eq!(disk.read(&name("state.json")), Ok(Some(b"old".to_vec())));
        let (_, result) = replaced_with(call, Fault::Delay(Duration::from_millis(1)));
        assert_eq!(result, Ok(()));
    }
}

#[test]
fn adm_7_1_a_power_cut_gives_the_lock_back_and_an_old_holder_never_does() {
    let disk = SimulatedDisk::new();
    let old = disk.lock(&name("lock")).expect("no failure").expect("the lock");
    disk.start_again();
    let _new = disk.lock(&name("lock")).expect("no failure").expect("the lock");
    drop(old);
    assert!(disk.lock(&name("lock")).expect("no failure").is_none());
}

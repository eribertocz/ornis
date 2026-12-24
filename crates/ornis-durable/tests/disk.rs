//! The door of the durable files: one suite for every implementation (ARC-2.2), and the atomic
//! replacement of a file (PRC-7.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_durable::{Disk, DiskError, Fault, FileName, SimulatedDisk, Sync, SystemDisk, replace};
use ornis_durable::{Room, RoomSource, SimulatedRoom, SystemRoom};
use std::io::Read;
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

/// The bytes are replaced where they are: the file is never cut nor made again (NET-2.9).
#[cfg(unix)]
#[test]
fn net_2_9_a_file_is_written_over_in_its_own_place() {
    use std::os::unix::fs::{FileExt, MetadataExt};
    let folder = new_folder("overwritten");
    let (disk, file) = (SystemDisk::new(&folder), name("key"));
    let secret = vec![b'k'; 10_000];
    disk.write(&file, &secret).expect("written");
    // Somebody has it open meanwhile, and sees that its own bytes changed.
    let open = std::fs::File::open(folder.join("key")).expect("open");
    disk.overwrite(&file).expect("written over");
    let mut seen = vec![1; secret.len()];
    open.read_exact_at(&mut seen, 0).expect("as long as it was");
    assert!(seen.iter().all(|byte| *byte == 0));
    let now = std::fs::metadata(folder.join("key")).expect("there").ino();
    assert_eq!(open.metadata().expect("readable").ino(), now);
}

/// What every folder of a disk keeps.
fn conformance(disk: &dyn Disk) {
    let (first, second) = (name("first.json"), name("second.json"));
    assert_eq!((disk.read(&first), disk.is_empty()), (Ok(None), Ok(true)));
    disk.write(&first, b"one two").expect("written");
    disk.write(&first, b"three").expect("written again");
    disk.append(&first, b" four", Sync::Durable).expect("added");
    disk.append(&second, b"five", Sync::Later).expect("created");
    assert_eq!(disk.read(&first), Ok(Some(b"three four".to_vec())));
    assert_eq!(disk.files(), Ok(vec![(first.clone(), 10), (second.clone(), 4)]));

    disk.overwrite(&second).expect("written over");
    assert_eq!(disk.read(&second), Ok(Some(vec![0; 4])), "as long as it was");
    assert!(disk.overwrite(&name("absent.json")).is_err());

    disk.truncate(&first, 5).expect("cut");
    disk.truncate(&first, 50).expect("a cut beyond the end changes nothing");
    assert_eq!(disk.read(&first), Ok(Some(b"three".to_vec())));
    disk.rename(&first, &second).expect("renamed over another");
    assert_eq!(disk.files(), Ok(vec![(second.clone(), 5)]));
    assert!(disk.rename(&first, &second).is_err());
    assert!(disk.truncate(&first, 0).is_err());

    // Neither a replacement nor a deletion waits for those who read the file, and they read what
    // was there.
    let mut readers = [&second, &second].map(|name| disk.reader(name).expect("no failure").expect("a file"));
    replace(disk, &second, b"newer").expect("replaced while it is open");
    assert_eq!(disk.read(&second), Ok(Some(b"newer".to_vec())));
    readers[1] = disk.reader(&second).expect("no failure").expect("a file");
    disk.remove(&second).expect("removed while it is open");
    disk.remove(&second).expect("an absent file is no error");
    for (reader, expected) in readers.iter_mut().zip(["three", "newer"]) {
        let mut text = String::new();
        reader.read_to_string(&mut text).expect("readable");
        assert_eq!(text, expected);
    }
    drop(readers);
    assert_eq!(disk.is_empty(), Ok(true));
    disk.keep_private(&[second]).expect("closed to the others");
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

/// A full disk takes room back in whole blocks: what a small file leaves is no room.
#[test]
fn prc_8_4_a_full_disk_has_room_again_when_a_large_file_is_emptied() {
    let disk = SimulatedDisk::new();
    let (large, small) = (name("reserve"), name("small"));
    disk.write(&large, &[1; 10_000]).expect("written");
    disk.write(&small, b"small").expect("written");
    disk.fault_at(0, Fault::FillAfter(0));
    assert_eq!(disk.append(&small, b"x", Sync::Durable), Err(DiskError::Full));
    disk.remove(&small).expect("removed");
    assert_eq!(disk.write(&small, b"x"), Err(DiskError::Full));
    disk.truncate(&large, 0).expect("emptied");
    assert_eq!(disk.write(&small, &[1; 8_192]), Ok(()));
    assert_eq!(disk.write(&large, b"x"), Err(DiskError::Full));
}

#[test]
fn prc_7_7_a_disk_that_refuses_changes_goes_on_refusing_until_it_works_again() {
    let disk = SimulatedDisk::new();
    disk.write(&name("a"), b"old").expect("written");
    // The rename is done, and its confirmation fails.
    disk.fault_at(0, Fault::RefuseAfter(1));
    assert!(disk.rename(&name("a"), &name("b")).is_err());
    assert!(disk.write(&name("a"), b"x").is_err() && disk.remove(&name("b")).is_err());
    assert_eq!(disk.files(), Ok(vec![(name("b"), 3)]));
    disk.work_again();
    assert_eq!(disk.remove(&name("b")), Ok(()));
}

/// The folder of [`prc_7_4_the_files_are_private_whatever_the_mask`], for the process it starts.
#[cfg(unix)]
const PRIVATE_FOLDER: &str = "ORNIS_TEST_PRIVATE_FOLDER";

/// The process with another mask: this program running only this test, with its folder given.
#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn prc_7_4_the_files_are_private_whatever_the_mask() {
    use std::os::unix::fs::PermissionsExt;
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

#[test]
fn prc_7_11_a_folder_with_anything_in_it_is_not_empty() {
    let folder = new_folder("empty");
    let disk = SystemDisk::new(&folder);
    assert_eq!(disk.is_empty(), Ok(true));
    std::fs::create_dir(folder.join("a folder")).expect("a folder");
    assert_eq!((disk.is_empty(), disk.files()), (Ok(false), Ok(vec![])));
    std::fs::remove_dir(folder.join("a folder")).expect("removed");
    std::fs::write(folder.join(".hidden"), b"").expect("written");
    assert_eq!((disk.is_empty(), disk.files()), (Ok(false), Ok(vec![])));
    assert_eq!(
        SystemDisk::new(folder.join("absent")).is_empty(),
        Err(DiskError::Missing)
    );
}

/// Make `link` a link to `target`; whether this account may (on Windows, not every one).
fn link(target: &std::path::Path, link: &std::path::Path) -> bool {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, link).is_ok();
    #[cfg(windows)]
    return std::os::windows::fs::symlink_file(target, link).is_ok();
}

#[test]
fn prc_7_11_no_file_is_opened_through_a_link() {
    let folder = new_folder("links");
    let outside = new_folder("links-outside");
    let disk = SystemDisk::new(&folder);
    let (present, absent) = (outside.join("present"), outside.join("absent"));
    std::fs::write(&present, b"of others").expect("written");
    #[cfg(unix)]
    let mode = {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&present, std::fs::Permissions::from_mode(0o644)).expect("changed");
        || std::fs::metadata(&present).expect("there").permissions().mode() & 0o777
    };
    let linked = name("linked");
    for target in [&present, &absent] {
        if !link(target, &folder.join("linked")) {
            return;
        }
        let refused = Err(DiskError::Refused);
        assert_eq!(disk.lock(&linked).map(|_| ()), refused);
        assert_eq!(disk.write(&linked, b"x"), refused);
        assert_eq!(disk.append(&linked, b"x", Sync::Durable), refused);
        assert_eq!(disk.append(&linked, b"x", Sync::Later), refused);
        assert_eq!(disk.truncate(&linked, 0), refused);
        assert_eq!(disk.reader(&linked).map(|_| ()), refused);
        assert_eq!(std::fs::read(&present).expect("readable"), b"of others");
        assert!(!absent.exists());
        // The files of a person may be links, only to be read.
        let of_a_person = SystemDisk::of_a_person(&folder);
        let content = std::fs::read(target).ok();
        assert_eq!(of_a_person.read(&linked), Ok(content));
        assert_eq!(of_a_person.write(&linked, b"x"), refused);
        #[cfg(unix)]
        assert_eq!(mode(), 0o644);
        // The link itself is of the folder: it can be replaced and deleted.
        replace(&disk, &linked, b"ours").expect("replaced");
        assert_eq!(disk.read(&linked), Ok(Some(b"ours".to_vec())));
        disk.remove(&linked).expect("removed");
    }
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

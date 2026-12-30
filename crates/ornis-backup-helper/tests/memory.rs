//! How much memory a large backup takes in both ends of the call together, over the real socket: less than 100 MB,
//! whatever its size, and with as many files as a manifest names less than the unit of the helper gives it. This file has
//! one test, because what is measured is the whole process.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::BackupError;
use ornis_backup_helper::{Filling, Found, LeftOut, Places, SmallFiles, Visit};
use ornis_local_call::{Caller, MESSAGE_LIMIT, Pieces, Receiver, SocketCaller, SocketReceiver};
use ornis_module::Folder;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::Arc;
use support::simulated::SimulatedPlaces;
use support::{ACCIPITER, TASK, World};

/// The most memory of both ends, for a few files of any size.
const LIMIT: u64 = 100_000_000;
/// The most memory for as many files as a manifest names: `MemoryMax` of the unit.
const MOST: u64 = 512 << 20;
/// How many of these files a manifest names, more or less: their names have 7 digits.
const NAMED: u32 = 600_000;

/// What the folder of a module has, which is in no memory.
#[derive(Clone, Copy)]
enum Content {
    /// One file with so many bytes.
    Large(u64),
    /// So many empty files.
    Many(u32),
}

/// The folders in memory, and one of them with that content.
struct WithContent {
    places: SimulatedPlaces,
    folder: PathBuf,
    content: Content,
}

impl Places for WithContent {
    fn read(&self, folder: &Folder, left_out: LeftOut<'_>, visit: Visit<'_>) -> Result<(), BackupError> {
        if folder.path != self.folder {
            return self.places.read(folder, left_out, visit);
        }
        match self.content {
            Content::Large(bytes) => {
                let content = &mut std::io::repeat(7).take(bytes);
                visit("large", Found::File { bytes, content })
            }
            Content::Many(files) => (0..files).try_for_each(|number| {
                let (bytes, content) = (0, &mut std::io::empty());
                visit(&format!("{number:07}"), Found::File { bytes, content })
            }),
        }
    }

    fn bytes(&self, folder: &Folder) -> Result<u64, BackupError> {
        self.places.bytes(folder)
    }

    fn room(&self, folder: &Folder) -> Result<u64, BackupError> {
        self.places.room(folder)
    }

    fn is_there(&self, folder: &Folder) -> Result<bool, BackupError> {
        self.places.is_there(folder)
    }

    fn set_aside(&self, folder: &Folder) -> Result<(), BackupError> {
        self.places.set_aside(folder)
    }

    fn bring_back(&self, folder: &Folder) -> Result<(), BackupError> {
        self.places.bring_back(folder)
    }

    fn forget_aside(&self, folder: &Folder) -> Result<(), BackupError> {
        self.places.forget_aside(folder)
    }

    fn take_place(&self, from: &Folder, to: &Folder) -> Result<(), BackupError> {
        self.places.take_place(from, to)
    }

    fn replace(&self, folder: &Folder, files: &SmallFiles, left_out: LeftOut<'_>) -> Result<(), BackupError> {
        self.places.replace(folder, files, left_out)
    }

    fn empty(&self, exchange: &Folder) -> Result<(), BackupError> {
        self.places.empty(exchange)
    }

    fn close(&self, exchange: &Folder) -> Result<Box<dyn Filling>, BackupError> {
        self.places.close(exchange)
    }

    fn give(&self, exchange: &Folder) -> Result<(), BackupError> {
        self.places.give(exchange)
    }
}

/// The file of the backup, as `ornis` writes and reads it.
struct Kept(File);

impl Pieces for Kept {
    fn take(&mut self, piece: &[u8]) -> std::io::Result<()> {
        self.0.write_all(piece)
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        let mut piece = Vec::with_capacity(MESSAGE_LIMIT);
        (&mut self.0).take(MESSAGE_LIMIT as u64).read_to_end(&mut piece)?;
        Ok(piece)
    }
}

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

/// Make a backup of a module with `content` over the socket, and check it when it is made: how both ended, and the bytes of
/// the file.
fn make_and_check(content: Content) -> (Value, Option<Value>, u64) {
    let world = World::through(support::sheets(), support::updater_files(), 0, |places| {
        let folder = ornis_module::Layout::linux(std::path::Path::new("/")).exchange(ACCIPITER);
        Arc::new(WithContent {
            places,
            folder,
            content,
        })
    });
    let _key = world.first_key();
    let copied = world.ask(&json!({ "kind": "copy", "module": "ceyx" }));
    assert_eq!(copied["outcome"], "done");
    let folder = std::env::temp_dir().join(format!("ornis-backup-memory-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("made");
    let own = std::fs::metadata(&folder).expect("readable");
    let mut receiver = SocketReceiver::listen(&folder.join("call"), own.uid(), own.gid()).expect("listening");
    let caller = SocketCaller::new(folder.join("call"), own.uid());
    let helper = world.helper;
    std::thread::spawn(move || {
        while receiver
            .serve_next_with(&mut |caller, message, stream| helper.answer(caller, message, stream))
            .is_ok()
        {}
    });
    let ask = |operation: Value, file: File| -> Value {
        let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
        let answer = caller.call_with(request.as_bytes(), &mut Kept(file)).expect("answered");
        serde_json::from_slice(&answer).expect("JSON")
    };
    let path = folder.join("backup.age");
    let made = ask(json!({ "kind": "backup" }), File::create_new(&path).expect("made"));
    let checked = (made["outcome"] == "done").then(|| {
        ask(
            json!({ "kind": "check", "recovery": null }),
            File::open(&path).expect("there"),
        )
    });
    let bytes = std::fs::metadata(&path).expect("there").len();
    std::fs::remove_dir_all(&folder).expect("removed");
    (made, checked, bytes)
}

/// `ORNIS_BACKUP_BYTES` makes it as large as one wants: 20 GB need that room in the temporary folder.
#[test]
#[ignore = "it needs a free 400 MB in the temporary folder: `just system` runs it"]
fn bkp_1_3_and_bkp_2_10_case_6k_a_backup_of_any_size_and_any_number_of_files_stays_in_its_memory() {
    let asked = std::env::var("ORNIS_BACKUP_BYTES").ok();
    let bytes = asked.map_or(300_000_000, |bytes| bytes.parse().expect("a number"));
    let is_right = |made: &Value, checked: Option<Value>| {
        let checked = checked.expect("made");
        assert_eq!(made["outcome"], "done", "{made}");
        assert_eq!(
            (&checked["outcome"], &checked["bytes"]),
            (&made["outcome"], &made["bytes"])
        );
    };
    let (made, checked, size) = make_and_check(Content::Large(bytes));
    is_right(&made, checked);
    assert!(size > bytes);
    let most = most_memory();
    assert!(most < LIMIT, "{bytes} bytes in {most} bytes of memory");
    let (made, checked, _) = make_and_check(Content::Many(NAMED));
    is_right(&made, checked);
    let most = most_memory();
    assert!(most < MOST, "{NAMED} files in {most} bytes of memory");
}

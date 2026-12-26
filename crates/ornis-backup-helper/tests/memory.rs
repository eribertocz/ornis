//! How much memory a large backup takes in both ends of the call together, over the real socket: less than 100 MB,
//! whatever its size. This file has one test, because what is measured is the whole process.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::BackupError;
use ornis_backup_helper::{Filling, Found, LeftOut, Places, SimulatedPlaces, Visit};
use ornis_local_call::{Caller, MESSAGE_LIMIT, Pieces, Receiver, SocketCaller, SocketReceiver};
use ornis_module::Folder;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::Arc;
use support::{ACCIPITER, TASK, World};

/// The most memory of both ends.
const LIMIT: u64 = 100_000_000;

/// The folders in memory, and in one of them a file as large as asked, which is in no memory.
struct WithALargeFile {
    places: SimulatedPlaces,
    folder: PathBuf,
    bytes: u64,
}

impl Places for WithALargeFile {
    fn read(&self, folder: &Folder, left_out: LeftOut<'_>, visit: Visit<'_>) -> Result<(), BackupError> {
        if folder.path != self.folder {
            return self.places.read(folder, left_out, visit);
        }
        let content = &mut std::io::repeat(7).take(self.bytes);
        let bytes = self.bytes;
        visit("large", Found::File { bytes, content })
    }

    fn bytes(&self, folder: &Folder) -> Result<u64, BackupError> {
        self.places.bytes(folder)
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

/// `ORNIS_BACKUP_BYTES` makes it as large as one wants: 20 GB need that room in the temporary folder.
#[test]
#[ignore = "it needs a free 300 MB in the temporary folder: `just system` runs it"]
fn bkp_1_3_a_backup_of_any_size_is_made_and_checked_in_less_than_100_mb() {
    let asked = std::env::var("ORNIS_BACKUP_BYTES").ok();
    let bytes = asked.map_or(300_000_000, |bytes| bytes.parse().expect("a number"));
    let world = World::through(support::sheets(), support::updater_files(), 0, |places| {
        let folder = ornis_module::Layout::linux(std::path::Path::new("/")).exchange(ACCIPITER);
        Arc::new(WithALargeFile { places, folder, bytes })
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
    let serving = std::thread::spawn(move || {
        for _ in 0..2 {
            let served = receiver.serve_next_with(&mut |_, message, stream| helper.answer(message, stream));
            served.expect("served");
        }
    });
    let ask = |operation: Value, file: File| -> Value {
        let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
        let answer = caller.call_with(request.as_bytes(), &mut Kept(file)).expect("answered");
        serde_json::from_slice(&answer).expect("JSON")
    };
    let path = folder.join("backup.age");
    let made = ask(json!({ "kind": "backup" }), File::create_new(&path).expect("made"));
    assert_eq!(made["outcome"], "done", "{made}");
    assert!(std::fs::metadata(&path).expect("there").len() > bytes);
    let checked = ask(
        json!({ "kind": "check", "recovery": null }),
        File::open(&path).expect("there"),
    );
    assert_eq!(
        (&checked["outcome"], &checked["bytes"]),
        (&made["outcome"], &made["bytes"])
    );
    serving.join().expect("ended");
    std::fs::remove_dir_all(&folder).expect("removed");
    let most = most_memory();
    assert!(most < LIMIT, "{bytes} bytes in {most} bytes of memory");
}

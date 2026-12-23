//! A real process killed by the system at every write of the state folder (PRC-7.2): the next
//! start finishes or undoes its task.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{Disk, DiskError, FileName, Lock, Sync, SystemDisk};
use ornis_record::Actor;
use ornis_task::{HOLD_FILE, JOURNAL_FILE};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use support::{STEPS, World};

const FOLDER: &str = "ORNIS_TEST_KILLED_FOLDER";
const STOP_AT: &str = "ORNIS_TEST_KILLED_STOP_AT";
const FINISH_FROM: &str = "ORNIS_TEST_KILLED_FINISH_FROM";

/// A folder of the computer that stops the process, for ever, before a chosen write. Each write
/// of bytes counts as two: before it, and in the middle of it.
struct StoppingDisk {
    disk: SystemDisk,
    writes: AtomicUsize,
    stop_at: usize,
}

impl StoppingDisk {
    fn count(&self) {
        if self.writes.fetch_add(1, Ordering::SeqCst) == self.stop_at {
            writeln!(std::io::stdout(), "stopped").expect("printed");
            std::io::stdout().flush().expect("printed");
            loop {
                std::thread::park();
            }
        }
    }
}

impl Disk for StoppingDisk {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        self.disk.reader(name)
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        self.count();
        self.disk.write(name, &bytes[..bytes.len() / 2])?;
        self.count();
        self.disk.write(name, bytes)
    }

    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError> {
        self.count();
        let (first, second) = bytes.split_at(bytes.len() / 2);
        self.disk.append(name, first, sync)?;
        self.count();
        self.disk.append(name, second, sync)
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        self.count();
        self.disk.truncate(name, length)
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        self.count();
        self.disk.rename(from, to)
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        self.count();
        self.disk.remove(name)
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        self.disk.files()
    }

    fn is_empty(&self) -> Result<bool, DiskError> {
        self.disk.is_empty()
    }

    fn keep_private(&self, files: &[FileName]) -> Result<(), DiskError> {
        self.disk.keep_private(files)
    }

    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError> {
        self.disk.lock(name)
    }
}

/// The process that is killed: this program running only this test, with its folder given.
#[test]
fn runs_the_task_when_it_is_the_process_to_kill() {
    let variable = |name| std::env::var(name).ok();
    let Some(folder) = variable(FOLDER) else { return };
    let number = |name| variable(name).and_then(|text| text.parse().ok()).expect("a number");
    let disk = StoppingDisk {
        disk: SystemDisk::new(folder),
        writes: AtomicUsize::new(0),
        stop_at: number(STOP_AT),
    };
    let world = World::start(Arc::new(disk), number(FINISH_FROM));
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
}

/// Run the task in another process and kill it at its write `stop_at`; whether it got there.
fn killed_at(folder: &Path, stop_at: usize, finish_from: usize) -> bool {
    let mut process = Command::new(std::env::current_exe().expect("this program"))
        .args(["--exact", "runs_the_task_when_it_is_the_process_to_kill", "--nocapture"])
        .env(FOLDER, folder)
        .env(STOP_AT, stop_at.to_string())
        .env(FINISH_FROM, finish_from.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .expect("this program runs");
    let output = BufReader::new(process.stdout.take().expect("its output"));
    let stopped = output.lines().any(|line| line.expect("text").ends_with("stopped"));
    if stopped {
        process.kill().expect("killed");
    }
    assert_eq!(process.wait().expect("ended").success(), !stopped);
    stopped
}

#[test]
fn prc_7_2_a_process_killed_at_every_write_is_finished_or_undone_at_the_next_start() {
    let (mut finished, mut undone) = (0, 0);
    for finish_from in [1, STEPS.len()] {
        for stop_at in 0.. {
            let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("killed-{finish_from}-{stop_at}"));
            let _absent = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).expect("a folder");
            let stopped = killed_at(&folder, stop_at, finish_from);
            let world = World::start(Arc::new(SystemDisk::new(&folder)), finish_from);
            let settled = world.engine.recover(&world).expect("recovered");
            let done = world.is_done();
            assert!(
                !world.exists(HOLD_FILE) && !world.exists(JOURNAL_FILE),
                "write {stop_at}"
            );
            if let Some(settled) = settled {
                assert_eq!(settled.finished, done, "write {stop_at}");
                *(if done { &mut finished } else { &mut undone }) += 1;
            }
            std::fs::remove_dir_all(&folder).expect("removed");
            if !stopped {
                assert!(done);
                break;
            }
        }
    }
    assert!(finished > 0 && undone > 0, "{finished} finished, {undone} undone");
}

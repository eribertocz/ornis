//! The check of the record (ADM-6.2) on any bytes, with or without the head of a real one: it
//! never panics, it goes on after whatever is there, and it never loses a line (ADM-6.5).
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_clock::FixedClock;
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_random::{CountingRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, HEAD_FILE, NewEntry, RECORD_FILE, Record, Target};
use std::sync::Arc;

const HEAD: &[u8] = include_bytes!("../../crates/ornis-record/contract/examples/record-head-1.json");

fuzz_target!(|data: &[u8]| {
    let Some((first, record_bytes)) = data.split_first() else {
        return;
    };
    let disk = SimulatedDisk::new();
    let file = |name| FileName::new(name).unwrap();
    disk.write(&file(RECORD_FILE), record_bytes).unwrap();
    if first % 2 == 0 {
        disk.write(&file(HEAD_FILE), HEAD).unwrap();
    }
    let lines = |bytes: &[u8]| bytes.iter().filter(|byte| **byte == b'\n').count();
    let (mut record, _) = Record::open(Arc::new(disk.clone())).unwrap();
    let entry = NewEntry {
        actor: Actor::ORNIS,
        action: Action::Backup,
        target: Target::new(),
        task: TaskIdentifier::draw(&CountingRandomness::starting_at(0)).unwrap(),
    };
    record
        .append(&FixedClock::at_unix_seconds(1_800_000_000), entry)
        .unwrap();
    let after = disk.read(&file(RECORD_FILE)).unwrap().unwrap();
    assert!(lines(&after) > lines(record_bytes));
    let kept = record_bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |end| end + 1);
    assert!(after.starts_with(&record_bytes[..kept]));
});

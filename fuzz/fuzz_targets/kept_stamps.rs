//! `stamps.jsonl` with any bytes (BKP-4.7): it never stops a start, and only a token that somebody signed says anything of the
//! record.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::seals::{STAMPS_FILE, StampsFile, altered_by_a_stamp};
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_record::Record;
use std::sync::Arc;

fuzz_target!(|data: &[u8]| {
    let disk: Arc<dyn Disk> = Arc::new(SimulatedDisk::new());
    let name = FileName::new(STAMPS_FILE).expect("a name");
    disk.write(&name, data).expect("written");
    let (record, _) = Record::open(disk.clone()).expect("an empty record");
    let altered = altered_by_a_stamp(&record, &disk).expect("read");
    // The record is empty: whatever was signed is seen after its last entry.
    assert!(altered.is_none_or(|entry| entry <= 1));
    let stamps = StampsFile::new(disk.clone());
    let before = stamps.all().expect("read");
    stamps.add(&before).expect("added");
    assert!(stamps.all().expect("read").len() >= before.len());
});
